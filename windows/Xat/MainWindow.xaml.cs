using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Threading;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using QRCoder;
using uniffi.xat_core;
using Windows.ApplicationModel.DataTransfer;
using Windows.Storage;
using Windows.Storage.Pickers;
using Windows.Storage.Streams;
using Windows.System;
using DispatcherQueue = Microsoft.UI.Dispatching.DispatcherQueue;
using DispatcherQueuePriority = Microsoft.UI.Dispatching.DispatcherQueuePriority;
using DispatcherQueueTimer = Microsoft.UI.Dispatching.DispatcherQueueTimer;

namespace Xat;

/// Rust calls this from its own threads; hop to the UI thread and coalesce bursts.
sealed class Listener : CoreListener
{
    readonly DispatcherQueue queue;
    readonly Action refresh;
    int pending;

    public Listener(DispatcherQueue queue, Action refresh)
    {
        this.queue = queue;
        this.refresh = refresh;
    }

    public void OnChange()
    {
        if (Interlocked.Exchange(ref pending, 1) == 1) return;
        queue.TryEnqueue(DispatcherQueuePriority.Low, () =>
        {
            Interlocked.Exchange(ref pending, 0);
            refresh();
        });
    }
}

public sealed partial class MainWindow : Window
{
    readonly WaCore core;
    readonly Updates updates = new();
    readonly ObservableCollection<ChatVM> chats = new();
    readonly ObservableCollection<MessageVM> messages = new();
    readonly List<string> attachments = new();
    readonly Dictionary<string, Action<MessageItem>> afterDownload = new();
    readonly HashSet<string> avatarRequested = new();
    readonly DispatcherQueueTimer voiceTimer;
    readonly DispatcherQueueTimer toastTimer;

    string? selected;
    string? shownQr;
    bool syncingSelection;
    MessageItem? editing;
    /// The message the next text, file or voice note answers.
    MessageItem? replyingTo;
    /// Preview card of the first link in the draft, and the link whose card was closed with ✕.
    DraftLink? draftLink;
    string? dismissedLink;
    readonly DispatcherQueueTimer linkTimer;
    PlaybackState playback = new(null, false, 0, 0);
    RecordingState recording = new(false, false, 0, 0);

    const string VoicePreviewId = "__voice_preview__";

    public MainWindow()
    {
        InitializeComponent();

        ExtendsContentIntoTitleBar = true;
        SetTitleBar(AppTitleBar);
        SystemBackdrop = new MicaBackdrop();
        AppWindow.SetIcon(Path.Combine(AppContext.BaseDirectory, "Xat.ico"));
        AppWindow.Resize(new Windows.Graphics.SizeInt32(1200, 800));

        ChatList.ItemsSource = chats;
        MessageList.ItemsSource = messages;

        voiceTimer = DispatcherQueue.CreateTimer();
        voiceTimer.Interval = TimeSpan.FromMilliseconds(100);
        voiceTimer.Tick += (_, _) => RefreshVoice();

        toastTimer = DispatcherQueue.CreateTimer();
        toastTimer.Interval = TimeSpan.FromSeconds(4);
        toastTimer.IsRepeating = false;
        toastTimer.Tick += (_, _) => Toast.IsOpen = false;

        // Build a link preview after a short pause in typing, like WhatsApp.
        linkTimer = DispatcherQueue.CreateTimer();
        linkTimer.Interval = TimeSpan.FromMilliseconds(600);
        linkTimer.IsRepeating = false;
        linkTimer.Tick += (_, _) => UpdateDraftLink(true);

        // Ctrl+R: reply to the last message (WhatsApp and Messages have the same command).
        var replyKey = new KeyboardAccelerator { Key = VirtualKey.R, Modifiers = VirtualKeyModifiers.Control };
        replyKey.Invoked += (_, args) => { args.Handled = true; ReplyToLast(); };
        Root.KeyboardAccelerators.Add(replyKey);

        core = new WaCore(new Listener(DispatcherQueue, Refresh));
        Closed += (_, _) => core.Save();
        Refresh();

        updates.Ready += version => DispatcherQueue.TryEnqueue(() =>
        {
            UpdateBar.Message = $"Xat {version} is ready to install.";
            UpdateBar.IsOpen = true;
        });
        updates.Start();
    }

    void OnRestartToUpdate(object sender, RoutedEventArgs e)
    {
        core.Save();
        updates.Restart();
    }

    // MARK: Refresh

    void Refresh()
    {
        ApplyStatus(core.Status());
        SyncChats();
        if (selected != null)
        {
            var header = core.ChatHeader(selected);
            HeaderName.Text = header.Name;
            HeaderSubtitle.Text = header.Subtitle;
            HeaderSubtitle.Visibility = Ui.Show(header.Subtitle.Length > 0);
            HeaderAvatar.DisplayName = header.Name;
            HeaderAvatar.ProfilePicture = Ui.Image(header.AvatarPath, 72);
            SyncMessages(core.Messages(selected), header.IsGroup);
            if (chats.FirstOrDefault(c => c.Jid == selected)?.Item.Unread > 0) core.OpenChat(selected);
            RunAfterDownload();
        }
        playback = core.Playback();
        foreach (var m in messages) m.UpdatePlayback(playback);
        UpdateDraftLink(false);
        RefreshVoice();
        if (core.TakeToast() is string t) ShowToast(t);
    }

    void ApplyStatus(CoreStatus status)
    {
        bool main = false;
        StartingRing.IsActive = true;
        StartingDetail.Text = "";
        switch (status)
        {
            case CoreStatus.Starting:
                StartingText.Text = "Starting…";
                break;
            case CoreStatus.Qr qr:
                if (shownQr != qr.Code) ShowQr(qr.Code);
                break;
            case CoreStatus.LoggedOut:
                StartingRing.IsActive = false;
                StartingText.Text = "This device was logged out";
                StartingDetail.Text = "Preparing a new code to link it again…";
                break;
            default:
                main = true;
                break;
        }
        var qrMode = status is CoreStatus.Qr;
        PairingView.Visibility = Ui.Show(qrMode);
        StartingView.Visibility = Ui.Show(!main && !qrMode);
        MainView.Visibility = Ui.Show(main);

        switch (status)
        {
            case CoreStatus.Syncing:
                StatusBar.Severity = InfoBarSeverity.Informational;
                StatusBar.Message = "Syncing chats…";
                StatusBar.IsOpen = true;
                break;
            case CoreStatus.Disconnected d:
                StatusBar.Severity = InfoBarSeverity.Warning;
                StatusBar.Message = d.Message;
                StatusBar.IsOpen = true;
                break;
            default:
                StatusBar.IsOpen = false;
                break;
        }
    }

    async void ShowQr(string code)
    {
        shownQr = code;
        using var data = new QRCodeGenerator().CreateQrCode(code, QRCodeGenerator.ECCLevel.M);
        var png = new PngByteQRCode(data).GetGraphic(10);
        // Awaited, never .Wait(): blocking here would deadlock the UI thread.
        var stream = new InMemoryRandomAccessStream();
        using (var writer = new DataWriter(stream.GetOutputStreamAt(0)))
        {
            writer.WriteBytes(png);
            await writer.StoreAsync();
            writer.DetachStream();
        }
        stream.Seek(0);
        var bmp = new BitmapImage();
        await bmp.SetSourceAsync(stream);
        if (shownQr == code) QrImage.Source = bmp;
    }

    void SyncChats()
    {
        var fresh = core.Chats(SearchBox.Text ?? "");
        syncingSelection = true;
        try
        {
            // Rebuild only when something actually changed; records compare by value.
            if (fresh.Length == chats.Count && fresh.Select((c, i) => c.Equals(chats[i].Item)).All(x => x)) return;
            for (int i = 0; i < fresh.Length; i++)
            {
                if (i < chats.Count && chats[i].Item.Equals(fresh[i])) continue;
                if (i < chats.Count) chats[i] = new ChatVM(fresh[i]);
                else chats.Add(new ChatVM(fresh[i]));
            }
            while (chats.Count > fresh.Length) chats.RemoveAt(chats.Count - 1);
            ChatList.SelectedItem = chats.FirstOrDefault(c => c.Jid == selected);
        }
        finally
        {
            syncingSelection = false;
        }
    }

    void SyncMessages(MessageItem[] fresh, bool isGroup)
    {
        // Messages are keyed by id: keep existing rows, replace changed ones, insert/remove the rest.
        var vms = new MessageVM[fresh.Length];
        var existing = messages.ToDictionary(m => m.Id);
        for (int i = 0; i < fresh.Length; i++)
        {
            var first = i == 0 || !Ui.SameDay(fresh[i - 1].Ts, fresh[i].Ts);
            if (existing.TryGetValue(fresh[i].Id, out var old) && old.Item.Equals(fresh[i]) && old.FirstOfDay == first)
                vms[i] = old;
            else
                vms[i] = new MessageVM(fresh[i], first, isGroup);
        }

        // Fast path for the common case: same rows, a few changed, or new ones appended.
        int common = 0;
        while (common < messages.Count && common < vms.Length && messages[common].Id == vms[common].Id) common++;
        if (common == messages.Count || common == vms.Length)
        {
            for (int i = 0; i < common; i++)
                if (!ReferenceEquals(messages[i], vms[i])) messages[i] = vms[i];
            for (int i = common; i < vms.Length; i++) messages.Add(vms[i]);
            while (messages.Count > vms.Length) messages.RemoveAt(messages.Count - 1);
        }
        else
        {
            messages.Clear();
            foreach (var v in vms) messages.Add(v);
        }
    }

    // MARK: Chat list

    void OnSearchChanged(AutoSuggestBox sender, AutoSuggestBoxTextChangedEventArgs args) => SyncChats();

    void OnChatSelected(object sender, SelectionChangedEventArgs e)
    {
        if (syncingSelection) return;
        if (ChatList.SelectedItem is not ChatVM chat || chat.Jid == selected) return;
        Select(chat.Jid);
    }

    void Select(string jid)
    {
        selected = jid;
        CancelEdit();
        CancelReply();
        attachments.Clear();
        RenderAttachments();
        Draft.Text = "";
        dismissedLink = null;
        if (recording.Active) core.VoiceDiscard();
        messages.Clear();
        EmptyState.Visibility = Visibility.Collapsed;
        Conversation.Visibility = Visibility.Visible;
        core.OpenChat(jid);
        Refresh();
        if (messages.Count > 0) MessageList.ScrollIntoView(messages[^1]);
        Draft.Focus(FocusState.Programmatic);
    }

    void OnChatContainerChanging(ListViewBase sender, ContainerContentChangingEventArgs args)
    {
        if (args.Item is ChatVM c && c.Item.AvatarPath == null && avatarRequested.Add(c.Jid))
            core.RequestAvatar(c.Jid);
    }

    // MARK: Messages

    void OnMessageContainerChanging(ListViewBase sender, ContainerContentChangingEventArgs args)
    {
        // Auto-download pictures and stickers as they scroll into view.
        if (args.Item is MessageVM m && selected != null && m.Item.Media is MediaItem media && !m.Item.Deleted
            && (media.Kind == MediaType.Image || media.Kind == MediaType.Sticker)
            && media.LocalPath == null && !media.Downloading && !media.Failed)
            core.Download(selected, m.Id);
    }

    static MessageVM? VmOf(object source) => (source as FrameworkElement)?.DataContext as MessageVM;

    void OnVisualTapped(object sender, TappedRoutedEventArgs e)
    {
        if (VmOf(sender) is not MessageVM m || m.Item.Media is not MediaItem media) return;
        if (media.Kind == MediaType.Sticker) return;
        WithMedia(m.Item, item => OpenFile(item.Media?.LocalPath));
    }

    void OnPlayClicked(object sender, RoutedEventArgs e)
    {
        if (VmOf(sender) is not MessageVM m) return;
        if (playback.PlayingId == m.Id) { core.TogglePause(); return; }
        WithMedia(m.Item, item => { if (item.Media?.LocalPath is string p) core.Play(item.Id, p); });
    }

    void OnDocClicked(object sender, RoutedEventArgs e)
    {
        if (VmOf(sender) is MessageVM m) WithMedia(m.Item, item => OpenFile(item.Media?.LocalPath));
    }

    void WithMedia(MessageItem m, Action<MessageItem> action)
    {
        if (selected == null || m.Media is not MediaItem media) return;
        if (media.LocalPath != null) action(m);
        else if (!media.Downloading)
        {
            afterDownload[m.Id] = action;
            core.Download(selected, m.Id);
        }
    }

    void RunAfterDownload()
    {
        if (afterDownload.Count == 0) return;
        foreach (var vm in messages.ToList())
        {
            if (!afterDownload.TryGetValue(vm.Id, out var action)) continue;
            if (vm.Item.Media?.LocalPath != null) { afterDownload.Remove(vm.Id); action(vm.Item); }
            else if (vm.Item.Media?.Failed == true) afterDownload.Remove(vm.Id);
        }
    }

    static void OpenFile(string? path)
    {
        if (path == null) return;
        try { Process.Start(new ProcessStartInfo(path) { UseShellExecute = true }); } catch { }
    }

    void OnMessageRightTapped(object sender, RightTappedRoutedEventArgs e)
    {
        if (VmOf(e.OriginalSource) is not MessageVM vm || e.OriginalSource is not FrameworkElement target) return;
        var m = vm.Item;
        var menu = new MenuFlyout();
        if (!m.Deleted && !m.Sending)
        {
            var reply = new MenuFlyoutItem { Text = "Reply", Icon = new FontIcon { Glyph = "\uE97A" } };
            reply.Click += (_, _) => StartReply(m);
            menu.Items.Add(reply);
        }
        if (!m.Deleted && m.Text.Length > 0)
        {
            var copy = new MenuFlyoutItem { Text = "Copy", Icon = new FontIcon { Glyph = "" } };
            copy.Click += (_, _) =>
            {
                var pkg = new DataPackage();
                pkg.SetText(m.Text);
                Clipboard.SetContent(pkg);
            };
            menu.Items.Add(copy);
        }
        if (m.CanEdit)
        {
            var edit = new MenuFlyoutItem { Text = "Edit", Icon = new FontIcon { Glyph = "" } };
            edit.Click += (_, _) => StartEdit(m);
            menu.Items.Add(edit);
        }
        if (menu.Items.Count > 0) menu.Items.Add(new MenuFlyoutSeparator());
        var del = new MenuFlyoutItem { Text = "Delete…", Icon = new FontIcon { Glyph = "" } };
        del.Click += (_, _) => ConfirmDelete(m);
        menu.Items.Add(del);
        menu.ShowAt(target, e.GetPosition(target));
        e.Handled = true;
    }

    async void ConfirmDelete(MessageItem m)
    {
        if (selected == null) return;
        var jid = selected;
        var dialog = new ContentDialog
        {
            XamlRoot = Content.XamlRoot,
            Title = "Delete message?",
            Content = m.CanDeleteForEveryone ? "You can delete it for everyone in this chat or only on this device." : "It will be deleted on this device.",
            CloseButtonText = "Cancel",
            DefaultButton = ContentDialogButton.Close,
        };
        if (m.CanDeleteForEveryone)
        {
            dialog.PrimaryButtonText = "Delete for everyone";
            dialog.SecondaryButtonText = "Delete for me";
        }
        else
        {
            dialog.PrimaryButtonText = "Delete for me";
        }
        var result = await dialog.ShowAsync();
        if (result == ContentDialogResult.Primary)
        {
            if (m.CanDeleteForEveryone) core.DeleteForEveryone(jid, m.Id);
            else core.DeleteForMe(jid, m.Id);
        }
        else if (result == ContentDialogResult.Secondary)
        {
            core.DeleteForMe(jid, m.Id);
        }
    }

    // MARK: Composer

    async void OnLinkTapped(object sender, TappedRoutedEventArgs e)
    {
        if (VmOf(sender) is not MessageVM vm || vm.Item.Link is not LinkItem link) return;
        e.Handled = true;
        if (Uri.TryCreate(link.Url, UriKind.Absolute, out var uri)) await Launcher.LaunchUriAsync(uri);
    }

    void OnQuoteTapped(object sender, TappedRoutedEventArgs e)
    {
        if (VmOf(sender) is not MessageVM vm || vm.Item.Quote is not QuoteItem q) return;
        e.Handled = true;
        if (messages.FirstOrDefault(x => x.Id == q.Id) is MessageVM original)
            MessageList.ScrollIntoView(original, ScrollIntoViewAlignment.Leading);
        else
            ShowToast("The original message isn't loaded");
    }

    void StartReply(MessageItem m)
    {
        CancelEdit();
        replyingTo = m;
        var tint = m.FromMe ? Ui.Accent : Ui.SenderBrush(m.SenderJid ?? m.SenderName ?? selected ?? "");
        ReplyBar.Fill = tint;
        ReplyTitle.Foreground = tint;
        ReplyTitle.Text = "Replying to " + (m.FromMe ? "You" : m.SenderName ?? HeaderName.Text);
        ReplyPreview.Text = Summary(m);
        ReplyBanner.Visibility = Visibility.Visible;
        Draft.Focus(FocusState.Programmatic);
        UpdateComposer();
    }

    void CancelReply()
    {
        if (replyingTo == null) return;
        replyingTo = null;
        ReplyBanner.Visibility = Visibility.Collapsed;
        UpdateComposer();
    }

    void OnCancelReply(object sender, RoutedEventArgs e) => CancelReply();

    void ReplyToLast()
    {
        if (selected != null && messages.LastOrDefault(x => !x.Item.Deleted && !x.Item.Sending) is MessageVM last)
            StartReply(last.Item);
    }

    /// One-line description of a message: its first line of text, or what kind of media it is.
    static string Summary(MessageItem m)
    {
        if (m.Text.Length > 0) return m.Text.Split('\n')[0];
        return m.Media?.Kind switch
        {
            MediaType.Image => "📷 Photo",
            MediaType.Video => "🎥 Video",
            MediaType.Gif => "GIF",
            MediaType.Audio => "🎵 Audio",
            MediaType.Voice => $"🎤 Voice message ({Ui.Duration(m.Media!.Seconds)})",
            MediaType.Document => $"📄 {m.Media!.FileName ?? "Document"}",
            MediaType.Sticker => "Sticker",
            _ => "",
        };
    }

    void StartEdit(MessageItem m)
    {
        CancelReply();
        editing = m;
        attachments.Clear();
        RenderAttachments();
        EditPreview.Text = m.Text;
        EditBanner.Visibility = Visibility.Visible;
        Draft.Text = m.Text;
        Draft.SelectionStart = Draft.Text.Length;
        Draft.Focus(FocusState.Programmatic);
        UpdateComposer();
    }

    void CancelEdit()
    {
        if (editing == null) return;
        editing = null;
        EditBanner.Visibility = Visibility.Collapsed;
        Draft.Text = "";
        UpdateComposer();
    }

    void OnCancelEdit(object sender, RoutedEventArgs e) => CancelEdit();

    void OnDraftChanged(object sender, TextChangedEventArgs e)
    {
        UpdateComposer();
        UpdateDraftLink(false);
        linkTimer.Stop();
        linkTimer.Start();
    }

    void UpdateDraftLink(bool fetch)
    {
        DraftLink? fresh = null;
        if (selected != null && editing == null && attachments.Count == 0)
            fresh = core.ComposerLink(Draft.Text, fetch);
        if (fresh != null && fresh.Link == dismissedLink) fresh = null;
        if (Equals(fresh, draftLink)) return;
        draftLink = fresh;
        DraftLinkBanner.Visibility = Ui.Show(fresh != null);
        if (fresh == null) return;
        var p = fresh.Preview;
        DraftLinkLoading.IsActive = p == null;
        DraftLinkLoading.Visibility = Ui.Show(p == null);
        DraftLinkTitle.Text = p == null ? "Loading preview…" : p.Title.Length > 0 ? p.Title : p.Domain;
        DraftLinkDescription.Text = p?.Description ?? "";
        DraftLinkDescription.Visibility = Ui.Show(!string.IsNullOrEmpty(p?.Description));
        DraftLinkDomain.Text = p?.Domain ?? "";
        DraftLinkDomain.Visibility = Ui.Show(p != null);
        DraftLinkThumb.Source = Ui.Image(p?.ThumbPath, 44);
        DraftLinkThumb.Visibility = Ui.Show(DraftLinkThumb.Source != null);
    }

    /// ✕ on the card: send this link without a preview.
    void OnDismissLink(object sender, RoutedEventArgs e)
    {
        dismissedLink = draftLink?.Link;
        UpdateDraftLink(false);
    }

    void UpdateComposer()
    {
        var canSend = Draft.Text.Trim().Length > 0 || attachments.Count > 0 || editing != null;
        SendButton.Visibility = Ui.Show(canSend);
        MicButton.Visibility = Ui.Show(!canSend);
        AttachButton.Visibility = Ui.Show(editing == null);
        SendGlyph.Glyph = editing == null ? "" : "";
        Draft.PlaceholderText = attachments.Count > 0 ? "Add a caption" : replyingTo != null ? "Reply" : "Message";
    }

    void OnDraftKeyDown(object sender, KeyRoutedEventArgs e)
    {
        var shift = Microsoft.UI.Input.InputKeyboardSource.GetKeyStateForCurrentThread(VirtualKey.Shift)
            .HasFlag(Windows.UI.Core.CoreVirtualKeyStates.Down);
        if (e.Key == VirtualKey.Enter && !shift)
        {
            e.Handled = true;
            Send();
        }
        else if (e.Key == VirtualKey.Escape && editing != null)
        {
            e.Handled = true;
            CancelEdit();
        }
        else if (e.Key == VirtualKey.Escape && replyingTo != null)
        {
            e.Handled = true;
            CancelReply();
        }
    }

    void OnSend(object sender, RoutedEventArgs e) => Send();

    void Send()
    {
        if (selected == null) return;
        var text = Draft.Text.Trim();
        if (editing is MessageItem m)
        {
            if (text.Length > 0 && text != m.Text) core.EditMessage(selected, m.Id, text);
            CancelEdit();
        }
        else if (attachments.Count > 0)
        {
            core.SendFiles(selected, attachments.ToArray(), text, replyingTo?.Id);
            attachments.Clear();
            RenderAttachments();
            CancelReply();
        }
        else if (text.Length > 0)
        {
            var link = core.ComposerLink(text, false)?.Link;
            core.SendText(selected, text, replyingTo?.Id, dismissedLink == null || link != dismissedLink);
            CancelReply();
        }
        Draft.Text = "";
        dismissedLink = null;
        UpdateDraftLink(false);
        UpdateComposer();
    }

    async void OnAttach(object sender, RoutedEventArgs e)
    {
        var picker = new FileOpenPicker { ViewMode = PickerViewMode.Thumbnail };
        picker.FileTypeFilter.Add("*");
        WinRT.Interop.InitializeWithWindow.Initialize(picker, WinRT.Interop.WindowNative.GetWindowHandle(this));
        var files = await picker.PickMultipleFilesAsync();
        if (files == null) return;
        AddAttachments(files.Select(f => f.Path));
    }

    void AddAttachments(IEnumerable<string> paths)
    {
        if (selected == null || editing != null) return;
        foreach (var p in paths)
            if (!string.IsNullOrEmpty(p) && File.Exists(p) && !attachments.Contains(p)) attachments.Add(p);
        RenderAttachments();
    }

    void RenderAttachments()
    {
        AttachmentsPanel.Children.Clear();
        foreach (var path in attachments)
        {
            var ext = Path.GetExtension(path).ToLowerInvariant();
            var glyph = ext is ".jpg" or ".jpeg" or ".png" or ".gif" or ".webp" or ".heic" or ".bmp" ? ""
                : ext is ".mp4" or ".mov" or ".mkv" or ".webm" or ".avi" ? ""
                : ext is ".mp3" or ".ogg" or ".opus" or ".m4a" or ".wav" or ".flac" ? ""
                : "";
            var remove = new Button { Padding = new Thickness(4), Background = Ui.Transparent, BorderThickness = new Thickness(0), Content = new FontIcon { Glyph = "", FontSize = 10 } };
            var captured = path;
            remove.Click += (_, _) => { attachments.Remove(captured); RenderAttachments(); };
            var chip = new Border
            {
                CornerRadius = new CornerRadius(14),
                Padding = new Thickness(10, 4, 4, 4),
                Background = Ui.Res("SubtleFillColorSecondaryBrush"),
                Child = new StackPanel
                {
                    Orientation = Orientation.Horizontal,
                    Spacing = 6,
                    Children =
                    {
                        new FontIcon { Glyph = glyph, FontSize = 14 },
                        new TextBlock { Text = Path.GetFileName(path), VerticalAlignment = VerticalAlignment.Center, MaxWidth = 220, TextTrimming = TextTrimming.CharacterEllipsis },
                        remove,
                    },
                },
            };
            AttachmentsPanel.Children.Add(chip);
        }
        AttachmentsScroller.Visibility = Ui.Show(attachments.Count > 0);
        // Files and the link card share a row; the text is a caption while files are attached.
        UpdateDraftLink(false);
        UpdateComposer();
    }

    void OnDragOver(object sender, DragEventArgs e)
    {
        if (selected == null || !e.DataView.Contains(StandardDataFormats.StorageItems)) return;
        e.AcceptedOperation = DataPackageOperation.Copy;
        e.DragUIOverride.Caption = "Attach";
        DropHint.Visibility = Visibility.Visible;
    }

    async void OnDrop(object sender, DragEventArgs e)
    {
        DropHint.Visibility = Visibility.Collapsed;
        if (!e.DataView.Contains(StandardDataFormats.StorageItems)) return;
        var items = await e.DataView.GetStorageItemsAsync();
        AddAttachments(items.OfType<StorageFile>().Select(f => f.Path));
    }

    // MARK: Voice notes

    void OnRecord(object sender, RoutedEventArgs e) => StartRecording();

    void StartRecording()
    {
        if (core.VoiceRecord() is string err) ShowToast(err);
        voiceTimer.Start();
        RefreshVoice();
    }

    void OnVoicePauseResume(object sender, RoutedEventArgs e)
    {
        if (recording.Paused) StartRecording();
        else if (core.VoicePause() is string err) ShowToast(err);
        RefreshVoice();
    }

    void OnVoicePreview(object sender, RoutedEventArgs e) => core.VoicePreviewToggle();

    void OnVoiceDiscard(object sender, RoutedEventArgs e)
    {
        core.VoiceDiscard();
        RefreshVoice();
    }

    void OnVoiceSend(object sender, RoutedEventArgs e)
    {
        if (selected == null) return;
        if (core.VoiceSend(selected, replyingTo?.Id) is string err) ShowToast(err);
        else CancelReply();
        RefreshVoice();
    }

    void RefreshVoice()
    {
        recording = core.VoiceState();
        if (!recording.Active) voiceTimer.Stop();
        VoiceBar.Visibility = Ui.Show(recording.Active);
        InputRow.Visibility = Ui.Show(!recording.Active);
        if (!recording.Active) return;

        var previewing = playback.PlayingId == VoicePreviewId;
        RecDot.Visibility = Ui.Show(!recording.Paused);
        VoicePreviewButton.Visibility = Ui.Show(recording.Paused);
        VoicePreviewGlyph.Glyph = previewing && !playback.Paused ? "" : "";
        VoicePauseGlyph.Glyph = recording.Paused ? "" : "";
        ToolTipService.SetToolTip(VoicePauseResume, recording.Paused ? "Continue recording" : "Pause and listen");
        if (recording.Paused)
        {
            VoiceMeter.Value = previewing && playback.Duration > 0 ? Math.Min(playback.Position / playback.Duration, 1) : 0;
            VoiceTime.Text = Ui.Duration(previewing ? playback.Position : recording.Seconds);
        }
        else
        {
            VoiceMeter.Value = recording.Level;
            VoiceTime.Text = Ui.Duration(recording.Seconds);
        }
    }

    // MARK: Toast

    void ShowToast(string text)
    {
        Toast.Message = text;
        Toast.IsOpen = true;
        toastTimer.Stop();
        toastTimer.Start();
    }
}
