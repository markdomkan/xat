using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;
using System.Linq;
using CommunityToolkit.Mvvm.ComponentModel;
using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>The list of chats, and the search that filters it.</summary>
public sealed partial class ChatListViewModel(ICore core, IRowFactory rows) : ObservableObject
{
    readonly HashSet<string> _requestedAvatars = [];

    public ObservableCollection<ChatRow> Chats { get; } = [];

    /// <summary>The chats are being replaced: the list may lose its selection, but the user didn't change it.</summary>
    public bool IsSyncing { get; private set; }

    /// <summary>The rows of `Chats` changed; still inside `IsSyncing`.</summary>
    public event Action? Synced;

    [ObservableProperty]
    public partial string Search { get; set; } = "";

    partial void OnSearchChanged(string value) => Refresh();

    public void Refresh()
    {
        var fresh = core.Chats(Search);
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

    public bool HasUnread(string chat) => Chats.Any(c => c.Id == chat && c.HasUnread);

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
