using System;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Threading;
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
using Xat.ViewModels;
using DispatcherQueue = Microsoft.UI.Dispatching.DispatcherQueue;
using DispatcherQueuePriority = Microsoft.UI.Dispatching.DispatcherQueuePriority;

namespace Xat;

/// Rust calls this from its own threads; hop to the UI thread and coalesce bursts.
sealed class Listener(DispatcherQueue queue) : CoreListener
{
    int pending;

    /// Called on the UI thread.
    public Action? Refresh { get; set; }

    public void OnChange()
    {
        if (Interlocked.Exchange(ref pending, 1) == 1) return;
        queue.TryEnqueue(DispatcherQueuePriority.Low, () =>
        {
            Interlocked.Exchange(ref pending, 0);
            Refresh?.Invoke();
        });
    }
}

/// Shows `MainViewModel` and passes it what the user does. Only what needs WinUI is here:
/// dialogs, menus, focus, scrolling and drag and drop.
public sealed partial class MainWindow : Window
{
    readonly Updates updates = new();
    readonly ForegroundMonitor foreground;
    readonly Notifier notifier = new();
    readonly TrayIcon tray;
    bool quitting;
    string? shownQr;
    ScrollViewer? messageScroller;

    public MainViewModel Model { get; }

    public MainWindow()
    {
        var listener = new Listener(DispatcherQueue.GetForCurrentThread());
        Model = new MainViewModel(new WaCore(listener), new WinUiRows(), notifier, OpenFile);
        InitializeComponent();

        ExtendsContentIntoTitleBar = true;
        SetTitleBar(AppTitleBar);
        SystemBackdrop = new MicaBackdrop();
        AppWindow.SetIcon(Path.Combine(AppContext.BaseDirectory, "Xat.ico"));
        AppWindow.Resize(new Windows.Graphics.SizeInt32(1200, 800));

        // Ctrl+R: reply to the last message (WhatsApp and Messages have the same command).
        var replyKey = new KeyboardAccelerator { Key = VirtualKey.R, Modifiers = VirtualKeyModifiers.Control };
        replyKey.Invoked += (_, args) => { args.Handled = true; Model.ReplyToLast(); };
        Root.KeyboardAccelerators.Add(replyKey);
        // Without this WinUI shows a "Ctrl+R" tooltip wherever the pointer rests in the window.
        Root.KeyboardAcceleratorPlacementMode = KeyboardAcceleratorPlacementMode.Hidden;

        Model.PropertyChanged += (_, e) => OnModelChanged(e.PropertyName);
        Model.ChatsSynced += SelectOpenChat;
        Model.ScrollRequested += row => MessageList.ScrollIntoView(row, ScrollIntoViewAlignment.Leading);
        Model.Composer.PropertyChanged += (_, e) => OnComposerChanged(e.PropertyName);
        Model.Composer.Attachments.CollectionChanged += (_, _) => RenderAttachments();
        // After the new text arrives to the box.
        Model.Composer.CursorMoved += at => DispatcherQueue.TryEnqueue(() =>
        {
            Draft.Focus(FocusState.Programmatic);
            Draft.SelectionStart = at;
        });
        foreground = new ForegroundMonitor(this, Model.SetForeground);
        tray = new TrayIcon(this, Path.Combine(AppContext.BaseDirectory, "Xat.ico"), Show, Quit, Model.Save);
        // Closing the window only hides it: Xat stays connected until the user quits from the tray icon.
        AppWindow.Closing += (_, args) =>
        {
            if (quitting || !tray.IsShown) return;
            args.Cancel = true;
            AppWindow.Hide();
        };
        Closed += (_, _) =>
        {
            tray.Dispose();
            notifier.Stop();
            Model.Save();
        };
        notifier.Opened += jid => DispatcherQueue.TryEnqueue(() => ShowChat(jid));
        notifier.Start();
        var qrClock = DispatcherQueue.CreateTimer();
        qrClock.Interval = TimeSpan.FromSeconds(1);
        qrClock.Tick += (_, _) => Model.UpdateQrCountdown(DateTimeOffset.UtcNow);
        qrClock.Start();

        listener.Refresh = Model.Refresh;
        Model.Refresh();

        updates.Ready += version => DispatcherQueue.TryEnqueue(() =>
        {
            UpdateBar.Message = Texts.T(TextKey.UpdateReady, version.ToString());
            UpdateBar.IsOpen = true;
        });
        updates.Start();
    }

    /// Brings the window in front, wherever it is: hidden, minimized or behind others.
    public void Show()
    {
        AppWindow.Show();
        if (AppWindow.Presenter is OverlappedPresenter { State: OverlappedPresenterState.Minimized } window) window.Restore();
        Activate();
        ForegroundMonitor.BringToFront(this);
    }

    void Quit()
    {
        quitting = true;
        Close();
    }

    /// The user clicked a notification.
    void ShowChat(string jid)
    {
        Show();
        Model.Select(jid);
        SelectOpenChat();
    }

    async void OnLogOut(object sender, RoutedEventArgs e)
    {
        var dialog = new ContentDialog
        {
            XamlRoot = Content.XamlRoot,
            Title = Texts.T(TextKey.LogOutTitle),
            Content = Model.LogOutWarning,
            PrimaryButtonText = Texts.T(TextKey.LogOut),
            CloseButtonText = Texts.T(TextKey.Cancel),
            DefaultButton = ContentDialogButton.Close,
        };
        if (await dialog.ShowAsync() == ContentDialogResult.Primary) Model.LogOut();
    }

    void OnNewQr(object sender, RoutedEventArgs e) => Model.NewQr();

    void OnRestartToUpdate(object sender, RoutedEventArgs e)
    {
        Model.Save();
        tray.Dispose();
        updates.Restart();
    }

    void OnModelChanged(string? property)
    {
        if (property == nameof(Model.Status) && Model.Status is CoreStatus.Qr qr && shownQr != qr.Code) ShowQr(qr.Code);
        if (property == nameof(Model.Selected)) Draft.Focus(FocusState.Programmatic);
        // The focus may have been in the search box or the list, which are now hidden.
        if (property == nameof(Model.IsSidebarVisible) && !Model.IsSidebarVisible) Draft.Focus(FocusState.Programmatic);
    }

    void OnComposerChanged(string? property)
    {
        var composer = Model.Composer;
        // A new list shows nothing selected until it is told again.
        if (property is nameof(composer.SelectedSuggestion) or nameof(composer.Suggestions)) DispatcherQueue.TryEnqueue(ShowSelectedMention);
        if (property == nameof(composer.ReplyingTo) && composer.IsReplying) Draft.Focus(FocusState.Programmatic);
        if (property == nameof(composer.Editing) && composer.IsEditing)
        {
            Draft.Focus(FocusState.Programmatic);
            // After the text of the message arrives to the box.
            DispatcherQueue.TryEnqueue(() => Draft.SelectionStart = Draft.Text.Length);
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

    // MARK: Chat list

    void SelectOpenChat() => ChatList.SelectedItem = Model.Chats.FirstOrDefault(c => c.Jid == Model.Selected);

    void OnChatSelected(object sender, SelectionChangedEventArgs e)
    {
        if (!Model.IsSyncingChats && ChatList.SelectedItem is ChatRow chat) Model.Select(chat.Jid);
    }

    void OnChatContainerChanging(ListViewBase sender, ContainerContentChangingEventArgs args)
    {
        if (!args.InRecycleQueue && args.Item is ChatRow chat) Model.Seen(chat);
    }

    // MARK: Messages

    void OnMessageContainerChanging(ListViewBase sender, ContainerContentChangingEventArgs args)
    {
        FollowTheEnd();
        if (!args.InRecycleQueue && args.Item is MessageRow message) Model.Seen(message);
        // Another message will use this container, and the pointer may not have left it.
        else if ((args.ItemContainer.ContentTemplateRoot as Panel)?.Children.OfType<Grid>().FirstOrDefault() is Grid row) ShowReactButton(row, false);
    }

    /// `KeepLastItemInView` follows the new messages, but it also scrolls down when a message gets a new row (a reaction,
    /// an edit) and only a part of the last one is on screen. So it is only for when the end is on screen.
    void FollowTheEnd()
    {
        if (messageScroller != null || ScrollerOf(MessageList) is not ScrollViewer scroller) return;
        messageScroller = scroller;
        scroller.ViewChanged += (_, _) =>
        {
            if (MessageList.ItemsPanelRoot is not ItemsStackPanel panel) return;
            var isAtEnd = scroller.ScrollableHeight - scroller.VerticalOffset < 2;
            panel.ItemsUpdatingScrollMode = isAtEnd ? ItemsUpdatingScrollMode.KeepLastItemInView : ItemsUpdatingScrollMode.KeepItemsInView;
        };
    }

    static ScrollViewer? ScrollerOf(DependencyObject parent)
    {
        for (var i = 0; i < VisualTreeHelper.GetChildrenCount(parent); i++)
        {
            var child = VisualTreeHelper.GetChild(parent, i);
            if ((child as ScrollViewer ?? ScrollerOf(child)) is ScrollViewer found) return found;
        }
        return null;
    }

    static MessageVM? VmOf(object source) => (source as FrameworkElement)?.DataContext as MessageVM;

    void OnVisualTapped(object sender, TappedRoutedEventArgs e)
    {
        if (VmOf(sender) is MessageVM m) Model.Open(m);
    }

    void OnPlayClicked(object sender, RoutedEventArgs e)
    {
        if (VmOf(sender) is MessageVM m) Model.PlayOrPause(m);
    }

    void OnWaveformSeek(Waveform sender, double fraction)
    {
        if (VmOf(sender) is MessageVM m) Model.PlayFrom(m, fraction);
    }

    void OnDocClicked(object sender, RoutedEventArgs e)
    {
        if (VmOf(sender) is MessageVM m) Model.Open(m);
    }

    static void OpenFile(string path)
    {
        try { Process.Start(new ProcessStartInfo(path) { UseShellExecute = true }); } catch { }
    }

    async void OnLinkTapped(object sender, TappedRoutedEventArgs e)
    {
        if (VmOf(sender)?.Link is not LinkItem link) return;
        e.Handled = true;
        if (Uri.TryCreate(link.Url, UriKind.Absolute, out var uri)) await Launcher.LaunchUriAsync(uri);
    }

    void OnQuoteTapped(object sender, TappedRoutedEventArgs e)
    {
        if (VmOf(sender)?.Quote is not QuoteItem quote) return;
        e.Handled = true;
        Model.ShowQuoted(quote.Id);
    }

    static void ShowReactButton(object row, bool visible)
    {
        var button = ((Grid)row).Children.OfType<Button>().First();
        button.Opacity = visible ? 1 : 0;
    }

    void OnMessagePointerEntered(object sender, PointerRoutedEventArgs e) => ShowReactButton(sender, true);

    void OnMessagePointerExited(object sender, PointerRoutedEventArgs e) => ShowReactButton(sender, false);

    void PickReaction(FrameworkElement target, MessageRow message) =>
        ReactionFlyouts.Pick(target, Model, message, emoji => React(message, emoji));

    void React(MessageRow message, string emoji)
    {
        Draft.Focus(FocusState.Programmatic);
        Model.React(message, emoji);
    }

    void OnReactClicked(object sender, RoutedEventArgs e)
    {
        if (VmOf(sender) is MessageVM m) PickReaction((Button)sender, m);
    }

    void OnReactionsClicked(object sender, RoutedEventArgs e)
    {
        if (VmOf(sender) is MessageVM m) ReactionFlyouts.ShowPeople((Button)sender, m, emoji => React(m, emoji));
    }

    void OnMessageRightTapped(object sender, RightTappedRoutedEventArgs e)
    {
        if (VmOf(e.OriginalSource) is not MessageVM vm || e.OriginalSource is not FrameworkElement target) return;
        var m = vm.Item;
        var menu = new MenuFlyout();
        if (vm.CanReply)
        {
            var reply = new MenuFlyoutItem { Text = Texts.T(TextKey.Reply), Icon = new FontIcon { Glyph = "\uE97A" } };
            reply.Click += (_, _) => Model.Composer.StartReply(m);
            menu.Items.Add(reply);
        }
        if (vm.CanReact)
        {
            var react = new MenuFlyoutItem { Text = Texts.T(TextKey.ReactEllipsis), Icon = new FontIcon { Glyph = "\uE76E" } };
            // After the menu closes, or it would take the emojis with it.
            react.Click += (_, _) => DispatcherQueue.TryEnqueue(() => PickReaction(target, vm));
            menu.Items.Add(react);
        }
        if (vm.TranscribeLabel is string label)
        {
            var transcribe = new MenuFlyoutItem { Text = label, Icon = new FontIcon { Glyph = "\uE8E4" } };
            transcribe.Click += (_, _) => Model.Transcribe(m);
            menu.Items.Add(transcribe);
        }
        if (vm.TextToCopy.Length > 0)
        {
            var copy = new MenuFlyoutItem { Text = Texts.T(TextKey.Copy), Icon = new FontIcon { Glyph = "" } };
            copy.Click += (_, _) =>
            {
                var pkg = new DataPackage();
                pkg.SetText(vm.TextToCopy);
                Clipboard.SetContent(pkg);
            };
            menu.Items.Add(copy);
        }
        if (m.CanEdit)
        {
            var edit = new MenuFlyoutItem { Text = Texts.T(TextKey.Edit), Icon = new FontIcon { Glyph = "" } };
            edit.Click += (_, _) => Model.Composer.StartEdit(m);
            menu.Items.Add(edit);
        }
        if (menu.Items.Count > 0) menu.Items.Add(new MenuFlyoutSeparator());
        var del = new MenuFlyoutItem { Text = Texts.T(TextKey.Delete), Icon = new FontIcon { Glyph = "" } };
        del.Click += (_, _) => ConfirmDelete(m);
        menu.Items.Add(del);
        menu.ShowAt(target, e.GetPosition(target));
        e.Handled = true;
    }

    async void ConfirmDelete(MessageItem m)
    {
        var dialog = new ContentDialog
        {
            XamlRoot = Content.XamlRoot,
            Title = Texts.T(TextKey.DeleteTitle),
            Content = Texts.T(m.CanDeleteForEveryone ? TextKey.DeleteChoice : TextKey.DeleteHereOnly),
            CloseButtonText = Texts.T(TextKey.Cancel),
            DefaultButton = ContentDialogButton.Close,
        };
        if (m.CanDeleteForEveryone)
        {
            dialog.PrimaryButtonText = Texts.T(TextKey.DeleteForEveryone);
            dialog.SecondaryButtonText = Texts.T(TextKey.DeleteForMe);
        }
        else
        {
            dialog.PrimaryButtonText = Texts.T(TextKey.DeleteForMe);
        }
        var result = await dialog.ShowAsync();
        if (result == ContentDialogResult.Primary)
        {
            if (m.CanDeleteForEveryone) Model.DeleteForEveryone(m);
            else Model.DeleteForMe(m);
        }
        else if (result == ContentDialogResult.Secondary)
        {
            Model.DeleteForMe(m);
        }
    }

    // MARK: Composer

    void OnCancelReply(object sender, RoutedEventArgs e) => Model.Composer.CancelReply();

    void OnCancelEdit(object sender, RoutedEventArgs e) => Model.Composer.CancelEdit();

    void OnDismissLink(object sender, RoutedEventArgs e) => Model.Composer.DismissLink();

    void OnSend(object sender, RoutedEventArgs e) => Model.Composer.Send();

    void ShowSelectedMention()
    {
        var composer = Model.Composer;
        if (!composer.HasSuggestions || composer.SelectedSuggestion < 0) return;
        Mentions.SelectedIndex = composer.SelectedSuggestion;
        Mentions.ScrollIntoView(Mentions.SelectedItem);
    }

    void OnMentionClicked(object sender, ItemClickEventArgs e) => Model.Composer.Mention((MentionCandidate)e.ClickedItem);

    void OnDraftSelectionChanged(object sender, RoutedEventArgs e) => Model.Composer.Cursor = Draft.SelectionStart + Draft.SelectionLength;

    /// The keys that drive the list of people to mention, while it is shown.
    bool MentionKey(VirtualKey key)
    {
        var composer = Model.Composer;
        if (!composer.HasSuggestions) return false;
        switch (key)
        {
            case VirtualKey.Up: composer.MoveSuggestion(-1); break;
            case VirtualKey.Down: composer.MoveSuggestion(1); break;
            case VirtualKey.Enter or VirtualKey.Tab: composer.Mention(); break;
            case VirtualKey.Escape: composer.DismissSuggestions(); break;
            default: return false;
        }
        return true;
    }

    void OnDraftKeyDown(object sender, KeyRoutedEventArgs e)
    {
        var composer = Model.Composer;
        var shift = Microsoft.UI.Input.InputKeyboardSource.GetKeyStateForCurrentThread(VirtualKey.Shift)
            .HasFlag(Windows.UI.Core.CoreVirtualKeyStates.Down);
        if (!shift && MentionKey(e.Key)) { }
        else if (e.Key == VirtualKey.Enter && !shift) composer.Send();
        else if (e.Key == VirtualKey.Escape && composer.IsEditing) composer.CancelEdit();
        else if (e.Key == VirtualKey.Escape && composer.IsReplying) composer.CancelReply();
        else return;
        e.Handled = true;
    }

    async void OnAttach(object sender, RoutedEventArgs e)
    {
        var picker = new FileOpenPicker { ViewMode = PickerViewMode.Thumbnail };
        picker.FileTypeFilter.Add("*");
        WinRT.Interop.InitializeWithWindow.Initialize(picker, WinRT.Interop.WindowNative.GetWindowHandle(this));
        var files = await picker.PickMultipleFilesAsync();
        if (files == null) return;
        Model.Composer.Attach(files.Select(f => f.Path));
    }

    void RenderAttachments()
    {
        AttachmentsPanel.Children.Clear();
        foreach (var path in Model.Composer.Attachments)
        {
            var ext = Path.GetExtension(path).ToLowerInvariant();
            var glyph = ext is ".jpg" or ".jpeg" or ".png" or ".gif" or ".webp" or ".heic" or ".bmp" ? ""
                : ext is ".mp4" or ".mov" or ".mkv" or ".webm" or ".avi" ? ""
                : ext is ".mp3" or ".ogg" or ".opus" or ".m4a" or ".wav" or ".flac" ? ""
                : "";
            var remove = new Button { Padding = new Thickness(4), Background = Ui.Transparent, BorderThickness = new Thickness(0), Content = new FontIcon { Glyph = "", FontSize = 10 } };
            var captured = path;
            remove.Click += (_, _) => Model.Composer.Attachments.Remove(captured);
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
    }

    void OnDragOver(object sender, DragEventArgs e)
    {
        if (!Model.Composer.CanAttach || !Model.HasSelection || Model.IsSettingsOpen || !e.DataView.Contains(StandardDataFormats.StorageItems)) return;
        e.AcceptedOperation = DataPackageOperation.Copy;
        e.DragUIOverride.Caption = Texts.T(TextKey.Attach);
        DropHint.Visibility = Visibility.Visible;
    }

    async void OnDrop(object sender, DragEventArgs e)
    {
        DropHint.Visibility = Visibility.Collapsed;
        if (Model.IsSettingsOpen || !e.DataView.Contains(StandardDataFormats.StorageItems)) return;
        var items = await e.DataView.GetStorageItemsAsync();
        Model.Composer.Attach(items.OfType<StorageFile>().Select(f => f.Path));
    }

    // MARK: Voice notes

    void OnRecord(object sender, RoutedEventArgs e) => Model.Record();

    void OnVoicePauseResume(object sender, RoutedEventArgs e) => Model.PauseOrResumeVoice();

    void OnVoicePreview(object sender, RoutedEventArgs e) => Model.Voice.TogglePreview();

    void OnVoiceDiscard(object sender, RoutedEventArgs e) => Model.Voice.Discard();

    void OnVoiceSend(object sender, RoutedEventArgs e) => Model.SendVoice();
}
