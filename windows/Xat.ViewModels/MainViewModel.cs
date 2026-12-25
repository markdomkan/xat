using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;
using System.Linq;
using System.Threading.Tasks;
using CommunityToolkit.Mvvm.ComponentModel;
using uniffi.xat_core;

namespace Xat.ViewModels;

/// Creates the rows, so the app can add its colours and images to them.
public interface IRowFactory
{
    ChatRow Chat(ChatItem item);
    MessageRow Message(MessageItem item, bool firstOfDay, bool isGroup);
}

/// Shows messages outside the window of Xat.
public interface INotifier
{
    void Remove(string jid);
    void Show(NotificationItem item);
}

/// What the window shows: the connection, the chats and the open conversation.
public sealed partial class MainViewModel(IWaCore core, IRowFactory rows, INotifier notifier, Action<string> openFile) : ObservableObject
{
    static readonly TimeSpan ToastTime = TimeSpan.FromSeconds(4);

    readonly HashSet<string> avatarsRequested = [];
    /// The channel of the account. The app shows only one for now.
    string channel = "";

    public ComposerViewModel Composer { get; } = new(core);
    public VoiceViewModel Voice { get; } = new(core);
    public ObservableCollection<ChatRow> Chats { get; } = [];
    public ObservableCollection<MessageRow> Messages { get; } = [];

    /// The chats are being replaced: the list may lose its selection, but the user didn't change it.
    public bool IsSyncingChats { get; private set; }
    /// The rows of `Chats` changed; still inside `IsSyncingChats`.
    public event Action? ChatsSynced;
    /// Show a message of the conversation.
    public event Action<MessageRow>? ScrollRequested;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsStarting), nameof(IsPairing), nameof(HasQr), nameof(IsQrExpired), nameof(IsReady), nameof(IsLoggedOut), nameof(IsWorking),
        nameof(IsChatVisible), nameof(IsSettingsVisible), nameof(LogOutWarning),
        nameof(StartingTitle), nameof(StartingDetail), nameof(StatusMessage), nameof(HasStatusMessage), nameof(IsDisconnected))]
    public partial CoreStatus Status { get; private set; } = new CoreStatus.Starting();

    [ObservableProperty]
    public partial string Search { get; set; } = "";

    /// The settings take the place of the chats.
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsChatVisible), nameof(IsSettingsVisible))]
    public partial bool IsSettingsOpen { get; private set; }

    /// The search box and the chats, at the left of the conversation.
    [ObservableProperty]
    public partial bool IsSidebarVisible { get; private set; } = true;

    /// Jid of the open chat.
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(HasSelection), nameof(HasNoSelection))]
    public partial string? Selected { get; private set; }

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(HeaderName), nameof(HeaderSubtitle), nameof(HasHeaderSubtitle), nameof(HeaderAvatar))]
    public partial ChatHeader? Header { get; private set; }

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(HasToast))]
    public partial string Toast { get; private set; } = "";

    public bool IsPairing => Status is CoreStatus.Qr or CoreStatus.QrExpired;
    public bool HasQr => Status is CoreStatus.Qr;
    public bool IsQrExpired => Status is CoreStatus.QrExpired;
    public bool IsLoggedOut => Status is CoreStatus.LoggedOut;
    public bool IsStarting => Status is CoreStatus.Starting or CoreStatus.LoggedOut;
    public bool IsWorking => !IsLoggedOut;
    public bool IsReady => !IsPairing && !IsStarting;
    public string StartingTitle => IsLoggedOut ? Texts.T(TextKey.LoggedOutTitle) : Texts.T(TextKey.Starting);
    public string StartingDetail => IsLoggedOut ? Texts.T(TextKey.LoggedOutDetail) : "";
    public bool IsDisconnected => Status is CoreStatus.Disconnected;
    public string StatusMessage => Status switch
    {
        CoreStatus.Syncing => Texts.T(TextKey.SyncingChats),
        CoreStatus.Disconnected d => d.Message,
        _ => "",
    };
    public bool HasStatusMessage => StatusMessage.Length > 0;

    public bool IsChatVisible => IsReady && !IsSettingsOpen;
    public bool IsSettingsVisible => IsReady && IsSettingsOpen;
    public string Version => core.Version();
    /// What logging out does, to confirm it. Offline, the phone can't be told.
    public string LogOutWarning => Texts.T(TextKey.LogOutWarning)
        + (IsDisconnected ? " " + Texts.T(TextKey.LogOutOffline) : "");

    public bool HasSelection => Selected != null;
    public bool HasNoSelection => !HasSelection;
    public string HeaderName => Header?.Name ?? "";
    public string HeaderSubtitle => Header?.Subtitle ?? "";
    public bool HasHeaderSubtitle => HeaderSubtitle.Length > 0;
    public string? HeaderAvatar => Header?.AvatarPath;
    public bool HasToast => Toast.Length > 0;

    /// Bring everything up to date with the core.
    public void Refresh()
    {
        if (core.Accounts() is [var account, ..]) (channel, Status) = (account.Channel, account.Status);
        if (Status is CoreStatus.Qr or CoreStatus.LoggedOut) ForgetAccount();
        UpdateQrCountdown(DateTimeOffset.UtcNow);
        SyncChats();
        if (Selected != null)
        {
            Header = core.ChatHeader(Selected);
            Composer.TakesFiles = Header.CanAttach;
            SyncMessages(core.Messages(Selected), Header.IsGroup);
            // Viewing the chat: keep it marked as read (the core waits until Xat is in front).
            if (Chats.FirstOrDefault(c => c.Jid == Selected)?.HasUnread == true) core.OpenChat(Selected);
            foreach (var file in core.TakeFilesToOpen(Selected)) openFile(file.Path);
        }
        var playback = core.Playback();
        foreach (var row in Messages) row.UpdatePlayback(playback);
        Composer.RefreshLink();
        Composer.RefreshMentions();
        Voice.Refresh(playback);
        var notifications = core.TakeNotifications();
        foreach (var jid in notifications.Remove) notifier.Remove(jid);
        foreach (var item in notifications.Show) notifier.Show(item);
        if (core.TakeToast() is string text) ShowToast(text);
    }

    public void Save() => core.Save();

    // MARK: Settings

    public void OpenSettings() => IsSettingsOpen = true;

    public void CloseSettings() => IsSettingsOpen = false;

    public void LogOut() => core.LogOut(channel);

    /// Nothing of the last account stays on screen for the next one.
    void ForgetAccount()
    {
        IsSettingsOpen = false;
        Search = "";
        avatarsRequested.Clear();
        if (Selected == null) return;
        Selected = null;
        Header = null;
        Messages.Clear();
        Composer.Open(null);
        if (Voice.IsActive) Voice.Discard();
    }

    /// How long the pairing code on screen has left. The window calls `UpdateQrCountdown` every second.
    [ObservableProperty]
    public partial string QrCountdown { get; private set; } = "";

    public void UpdateQrCountdown(DateTimeOffset now)
    {
        if (Status is not CoreStatus.Qr qr) return;
        var left = Math.Max(0, qr.ExpiresAt - now.ToUnixTimeSeconds());
        QrCountdown = Texts.T(TextKey.ExpiresIn, $"{left / 60}:{left % 60:00}");
    }

    /// New pairing codes, after the last ones expired.
    public void NewQr() => core.NewQr(channel);

    /// Others see the user online only while Xat is in front.
    public void SetForeground(bool foreground) => core.SetForeground(foreground);

    public void ToggleSidebar() => IsSidebarVisible = !IsSidebarVisible;

    // MARK: Chats

    partial void OnSearchChanged(string value) => SyncChats();

    void SyncChats()
    {
        var fresh = core.Chats(Search);
        // Rebuild only what actually changed; records compare by value.
        if (fresh.SequenceEqual(Chats.Select(c => c.Item))) return;
        IsSyncingChats = true;
        try
        {
            for (var i = 0; i < fresh.Length; i++)
            {
                if (i == Chats.Count) Chats.Add(rows.Chat(fresh[i]));
                else if (!Chats[i].Item.Equals(fresh[i])) Chats[i] = rows.Chat(fresh[i]);
            }
            while (Chats.Count > fresh.Length) Chats.RemoveAt(Chats.Count - 1);
            ChatsSynced?.Invoke();
        }
        finally
        {
            IsSyncingChats = false;
        }
    }

    public void Select(string jid)
    {
        CloseSettings();
        if (jid == Selected) return;
        Selected = jid;
        Composer.Open(jid);
        if (Voice.IsActive) Voice.Discard();
        Messages.Clear();
        core.OpenChat(jid);
        Refresh();
        if (Messages.Count > 0) ScrollRequested?.Invoke(Messages[^1]);
    }

    /// The row is on screen: ask for its picture, once.
    public void Seen(ChatRow chat)
    {
        if (chat.Item.AvatarPath == null && avatarsRequested.Add(chat.Jid)) core.RequestAvatar(chat.Jid);
    }

    // MARK: Messages

    void SyncMessages(MessageItem[] fresh, bool isGroup)
    {
        // Messages are keyed by id: keep existing rows, replace changed ones, insert/remove the rest.
        var updated = new MessageRow[fresh.Length];
        var existing = Messages.ToDictionary(m => m.Id);
        for (var i = 0; i < fresh.Length; i++)
        {
            var first = i == 0 || !Format.SameDay(fresh[i - 1].Ts, fresh[i].Ts);
            var keeps = existing.TryGetValue(fresh[i].Id, out var old) && old.Shows(fresh[i]) && old.FirstOfDay == first;
            updated[i] = keeps ? old! : rows.Message(fresh[i], first, isGroup);
        }

        // Change the list in place: emptying it throws away where the user had scrolled to. In a long
        // conversation every new message pushes the oldest one out, so the first rows do move.
        var kept = updated.Select(m => m.Id).ToHashSet();
        for (var i = Messages.Count - 1; i >= 0; i--)
            if (!kept.Contains(Messages[i].Id)) Messages.RemoveAt(i);
        for (var i = 0; i < updated.Length; i++)
        {
            if (i < Messages.Count && Messages[i].Id == updated[i].Id)
            {
                if (!ReferenceEquals(Messages[i], updated[i])) Messages[i] = updated[i];
                continue;
            }
            // New here, or it changed places.
            for (var j = i + 1; j < Messages.Count; j++)
            {
                if (Messages[j].Id != updated[i].Id) continue;
                Messages.RemoveAt(j);
                break;
            }
            Messages.Insert(i, updated[i]);
        }
    }

    /// The row is on screen: the core downloads pictures and stickers by itself.
    public void Seen(MessageRow message)
    {
        if (Selected != null && message.IsVisual) core.MessageSeen(Selected, message.Id);
    }

    /// Open the file of a message; the core downloads it first if needed.
    public void Open(MessageRow message)
    {
        if (Selected != null) core.OpenFile(Selected, message.Id);
    }

    /// Write down what an audio says.
    public void Transcribe(MessageItem message)
    {
        if (Selected != null) core.Transcribe(Selected, message.Id);
    }

    public void PlayOrPause(MessageRow message)
    {
        if (Selected != null) core.PlayOrPause(Selected, message.Id);
    }

    /// Play an audio message from a fraction (from 0 to 1) of its length.
    public void PlayFrom(MessageRow message, double fraction)
    {
        if (Selected != null) core.PlayFrom(Selected, message.Id, fraction);
    }

    /// Show the message that a reply quotes.
    public void ShowQuoted(string id)
    {
        if (Messages.FirstOrDefault(m => m.Id == id) is MessageRow original) ScrollRequested?.Invoke(original);
        else ShowToast(Texts.T(TextKey.OriginalNotLoaded));
    }

    /// Reply to the newest message that can be answered.
    public void ReplyToLast()
    {
        if (Messages.LastOrDefault(m => m.CanReply) is MessageRow last) Composer.StartReply(last.Item);
    }

    /// The emojis to offer first.
    public string[] QuickReactions { get; } = core.QuickReactions();

    /// The emojis whose name contains the text, or all of them.
    public EmojiGroup[] Emojis(string text) => core.Emojis(text);

    /// React with an emoji, or remove the reaction if it already is that one.
    public void React(MessageRow message, string emoji)
    {
        if (Selected != null) core.ToggleReaction(Selected, message.Id, emoji);
    }

    public void DeleteForEveryone(MessageItem message)
    {
        if (Selected != null) core.DeleteForEveryone(Selected, message.Id);
    }

    public void DeleteForMe(MessageItem message)
    {
        if (Selected != null) core.DeleteForMe(Selected, message.Id);
    }

    // MARK: Voice notes

    public void Record() => ShowError(Voice.Record());

    public void PauseOrResumeVoice() => ShowError(Voice.PauseOrResume());

    public void SendVoice()
    {
        if (Selected == null) return;
        var error = Voice.Send(Selected, Composer.ReplyingTo?.Id);
        if (error == null) Composer.CancelReply();
        ShowError(error);
    }

    // MARK: Toast

    void ShowError(string? error)
    {
        if (error != null) ShowToast(error);
    }

    int toasts;

    async void ShowToast(string text)
    {
        Toast = text;
        var mine = ++toasts;
        await Task.Delay(ToastTime);
        if (mine == toasts) Toast = "";
    }
}
