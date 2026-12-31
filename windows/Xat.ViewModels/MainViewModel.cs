using System;
using CommunityToolkit.Mvvm.ComponentModel;
using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>Everything the window shows, and what one part of it changes in the others.</summary>
public sealed partial class MainViewModel : ObservableObject
{
    readonly ICore _core;
    readonly INotifier _notifier;
    readonly OpenChat _openChat = new();

    public MainViewModel(ICore core, IRowFactory rows, INotifier notifier, IUpdates updates, Action<string> openFile)
    {
        _core = core;
        _notifier = notifier;
        Toast = new ToastViewModel();
        Accounts = new AccountsViewModel(core);
        ChatList = new ChatListViewModel(core, rows);
        Composer = new ComposerViewModel(core, _openChat);
        Conversation = new ConversationViewModel(core, rows, _openChat, Composer, Toast);
        Files = new FilesViewModel(core, _openChat, openFile);
        Player = new PlayerViewModel(core, _openChat);
        Voice = new VoiceViewModel(core, _openChat, Toast);
        Updates = new UpdatesViewModel(updates);
        News = new NewsViewModel(core);
        Version = core.Version();
        Accounts.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName == nameof(Accounts.IsReady)) NotifyWhatIsVisible();
        };
        Accounts.Linking.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName == nameof(LinkingViewModel.IsActive)) NotifyWhatIsVisible();
        };
        News.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName == nameof(News.HasNews)) NotifyWhatIsVisible();
        };
    }

    public AccountsViewModel Accounts { get; }
    public ChatListViewModel ChatList { get; }
    public ConversationViewModel Conversation { get; }
    public ComposerViewModel Composer { get; }
    public FilesViewModel Files { get; }
    public PlayerViewModel Player { get; }
    public VoiceViewModel Voice { get; }
    public ToastViewModel Toast { get; }
    public UpdatesViewModel Updates { get; }
    public NewsViewModel News { get; }
    public string Version { get; }

    /// <summary>The settings take the place of the chats.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsChatVisible), nameof(IsSettingsVisible), nameof(IsLinkingVisible))]
    public partial bool IsSettingsOpen { get; private set; }

    /// <summary>The search box and the chats, at the left of the conversation.</summary>
    [ObservableProperty]
    public partial bool IsSidebarVisible { get; private set; } = true;

    public bool IsChatVisible => Accounts.IsReady && !News.HasNews && !IsSettingsOpen;
    public bool IsSettingsVisible => Accounts.IsReady && !News.HasNews && IsSettingsOpen && !Accounts.Linking.IsActive;
    /// <summary>Without any account, or in place of the settings while one more is added.</summary>
    public bool IsLinkingVisible => Accounts.Linking.IsActive && (!Accounts.IsReady || (IsSettingsOpen && !News.HasNews));
    public bool IsNewsVisible => Accounts.IsReady && News.HasNews;

    /// <summary>The open chat.</summary>
    public string? Selected => _openChat.Id;
    public bool HasSelection => Selected != null;
    public bool HasNoSelection => !HasSelection;

    /// <summary>Bring everything up to date with the core.</summary>
    public void Refresh()
    {
        Accounts.Refresh();
        if (Accounts.IsWaitingToLink) StartOver();
        if (Selected is string open && _core.ChannelOf(open) is string channel && Accounts.IsUnlinked(channel)) ChangeChat(null);
        ChatList.Refresh();
        // The chat on screen stays read: the core waits until Xat is in front.
        if (Selected is string chat && _core.HasUnread(chat)) _core.OpenChat(chat);
        Conversation.Refresh();
        Files.Refresh();
        Player.Refresh(Conversation.Messages);
        Composer.TakesFiles = Conversation.CanAttach;
        Composer.Refresh();
        Voice.Refresh();
        News.Refresh();
        Notify(_core.TakeNotifications());
        if (_core.TakeToast() is string text) Toast.Show(text);
    }

    void NotifyWhatIsVisible()
    {
        OnPropertyChanged(nameof(IsChatVisible));
        OnPropertyChanged(nameof(IsSettingsVisible));
        OnPropertyChanged(nameof(IsLinkingVisible));
        OnPropertyChanged(nameof(IsNewsVisible));
    }

    void Notify(NotificationChanges changes)
    {
        foreach (var chat in changes.Remove) _notifier.Remove(chat);
        foreach (var item in changes.Show) _notifier.Show(item);
    }

    /// <summary>Open a chat.</summary>
    public void Select(string chat)
    {
        CloseSettings();
        if (chat == Selected) return;
        ChangeChat(chat);
        _core.OpenChat(chat);
        Refresh();
        Conversation.ScrollToEnd();
    }

    /// <summary>It is in the list once something is sent.</summary>
    public void Start(NewChat chat)
    {
        ChatList.Search = "";
        Select(chat.Id);
    }

    void ChangeChat(string? chat)
    {
        _openChat.Id = chat;
        OnPropertyChanged(nameof(Selected));
        OnPropertyChanged(nameof(HasSelection));
        OnPropertyChanged(nameof(HasNoSelection));
        Composer.StartOver();
        Voice.DiscardIfActive();
        Conversation.Messages.Clear();
    }

    /// <summary>Nothing of the last account stays on screen for the next one.</summary>
    void StartOver()
    {
        CloseSettings();
        ChatList.StartOver();
    }

    public void OpenSettings() => IsSettingsOpen = true;

    public void CloseSettings() => IsSettingsOpen = false;

    public void ToggleSidebar() => IsSidebarVisible = !IsSidebarVisible;

    /// <summary>Send the voice note, as an answer if one was being written.</summary>
    public void SendVoice()
    {
        if (Voice.Send(Composer.ReplyingTo?.Id)) Composer.CancelReply();
    }

    /// <summary>Others see the user online only while Xat is in front.</summary>
    public void SetForeground(bool isForeground) => _core.SetForeground(isForeground);

    public void Save() => _core.Save();
}
