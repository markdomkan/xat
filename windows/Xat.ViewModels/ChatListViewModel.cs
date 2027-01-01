using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;
using System.Linq;
using CommunityToolkit.Mvvm.ComponentModel;
using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>The list of chats, and the search and the channel that filter it.</summary>
public sealed partial class ChatListViewModel(ICore core, IRowFactory rows) : ObservableObject
{
    readonly HashSet<string> _requestedAvatars = [];
    /// <summary>The one that filters the list. `null` for all of them.</summary>
    string? _channel;

    public ObservableCollection<ChatRow> Chats { get; } = [];

    /// <summary>The ones that can be started with whoever the search names.</summary>
    [ObservableProperty]
    public partial IReadOnlyList<NewChat> NewChats { get; private set; } = [];

    [ObservableProperty]
    public partial bool CanStartChats { get; private set; }

    /// <summary>The user asked for a new chat and is about to write in the search who it is with.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(ShowsNewChatHint))]
    public partial bool IsNamingSomeone { get; set; }

    public bool ShowsNewChatHint => IsNamingSomeone && Search.Length == 0;

    /// <summary>The chats are being replaced: the list may lose its selection, but the user didn't change it.</summary>
    public bool IsSyncing { get; private set; }

    /// <summary>The rows of `Chats` changed; still inside `IsSyncing`.</summary>
    public event Action? Synced;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(ShowsNewChatHint))]
    public partial string Search { get; set; } = "";

    partial void OnSearchChanged(string value) => Refresh();

    /// <summary>Empty when there is only one channel: there is nothing to choose.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(HasFilters))]
    public partial IReadOnlyList<FilterRow> Filters { get; private set; } = [];

    public bool HasFilters => Filters.Count > 0;

    /// <summary>Shows only the chats of that channel, or all of them.</summary>
    public void Filter(FilterRow filter)
    {
        _channel = filter.Item.Channel;
        Refresh();
    }

    /// <summary>In any channel: the chosen one may not have someone new.</summary>
    public void NameSomeone()
    {
        _channel = null;
        Search = "";
        IsNamingSomeone = true;
        Refresh();
    }

    public void Refresh()
    {
        RefreshFilters();
        RefreshChats();
        var newChats = core.NewChats(Search, _channel);
        if (!newChats.SequenceEqual(NewChats)) NewChats = newChats;
        CanStartChats = core.CanStartChats();
    }

    void RefreshFilters()
    {
        var fresh = core.ChannelFilters();
        // The account of that channel is gone.
        if (!fresh.Any(f => f.Channel == _channel)) _channel = null;
        var shown = Filters.Select(f => (f.Item, f.IsChosen));
        if (fresh.Select(f => (f, f.Channel == _channel)).SequenceEqual(shown)) return;
        Filters = [.. fresh.Select(f => new FilterRow(f, f.Channel == _channel))];
    }

    void RefreshChats()
    {
        var fresh = core.Chats(Search, _channel);
        // Rebuild only what actually changed; records compare by value.
        if (fresh.SequenceEqual(Chats.Select(c => c.Item))) return;
        IsSyncing = true;
        try
        {
            Replace(fresh);
            Synced?.Invoke();
        }
        finally
        {
            IsSyncing = false;
        }
    }

    void Replace(ChatItem[] fresh)
    {
        while (Chats.Count > fresh.Length) Chats.RemoveAt(Chats.Count - 1);
        for (var i = 0; i < fresh.Length; i++)
        {
            if (i == Chats.Count) Chats.Add(rows.Chat(fresh[i]));
            else if (!Chats[i].Item.Equals(fresh[i])) Chats[i] = rows.Chat(fresh[i]);
        }
    }

    /// <summary>The row is on screen: ask for its picture, once.</summary>
    public void Seen(ChatRow chat)
    {
        if (chat.Item.AvatarPath == null && _requestedAvatars.Add(chat.Id)) core.RequestAvatar(chat.Id);
    }

    /// <summary>Nothing of the last account stays for the next one.</summary>
    public void StartOver()
    {
        Search = "";
        _requestedAvatars.Clear();
    }
}
