using System;
using System.Collections.Generic;
using System.Linq;
using uniffi.xat_core;

namespace Xat.Tests;

/// <summary>Stands in for the core: answers with what each test sets and writes down what it is asked.</summary>
sealed class FakeCore : ICore
{
    public AccountItem[] AccountList = [Sample.Account()];
    public ChatItem[] ChatList = [];
    public MessageItem[] MessageList = [];
    public DraftLink? DraftLink;
    public MentionCandidate[] People = [];
    public FileItem[] Files = [];
    public NotificationChanges Notifications = new([], []);
    public string? VoiceError;
    public RecordingState Recording = new(false, false, false, 0, 0);
    public PlaybackState Now = new(null, false, 0, 0);
    public readonly List<string> Calls = [];

    public AccountItem[] Accounts() => AccountList;
    public string Version() => "1.2.3";
    public ReleaseItem[] Releases { get; set; } = [];
    public ReleaseItem[] News() => Releases;
    public ReleaseItem[] PublishedNews { get; set; } = [];
    public bool RecallNews() => (Releases = PublishedNews).Length > 0;
    public void DismissNews() => Releases = [];
    public void LogOut(string channel) => Calls.Add($"log out of {channel}");
    /// <summary>Of the chats that are not from the first account.</summary>
    public readonly Dictionary<string, string> ChatChannels = [];
    public string? ChannelOf(string chat) => ChatChannels.GetValueOrDefault(chat, "channel");
    public void Link(string channel) => Calls.Add($"link {channel}");
    public void SubmitLogin(string channel, string[] answers) => Calls.Add($"submit {string.Join(", ", answers)} to {channel}");
    public void CancelLinking(string channel) => Calls.Add($"cancel linking {channel}");
    public ChatItem[] Chats(string query, string? channel) =>
        [.. ChatList.Where(c => (channel == null || ChannelOf(c.Id) == channel) && c.Name.Contains(query, StringComparison.OrdinalIgnoreCase))];
    public NewChat[] NewChatList = [];
    public bool CanStartChats() => NewChatList.Length > 0;
    public NewChat[] NewChats(string query, string? channel) => [.. NewChatList.Where(c => query.Length > 0 && c.Id.EndsWith(query, StringComparison.Ordinal))];
    public ChannelFilter[] Filters = [];
    public ChannelFilter[] ChannelFilters() => Filters;
    public uint UnreadChats() => (uint)ChatList.Count(c => c.Unread > 0);
    public bool HasUnread(string chat) => ChatList.Any(c => c.Id == chat && c.Unread > 0);
    public ChatHeader ChatHeader(string chat) => new(chat, "", null, false, true);
    public MessageItem[] Messages(string chat) => MessageList;
    public void OpenChat(string chat) => Calls.Add($"open {chat}");
    public void SetForeground(bool foreground) => Calls.Add($"foreground {foreground}");
    public void RequestAvatar(string id) => Calls.Add($"avatar {id}");
    public NotificationChanges TakeNotifications()
    {
        var changes = Notifications;
        Notifications = new([], []);
        return changes;
    }
    public string? TakeToast() => null;
    public void Save() { }

    public void MessageSeen(string chat, string id) => Calls.Add($"seen {id}");
    public void OpenFile(string chat, string id) => Calls.Add($"file {id}");
    public void Transcribe(string chat, string id) => Calls.Add($"transcribe {id}");
    public FileItem[] TakeFilesToOpen(string chat)
    {
        var files = Files;
        Files = [];
        return files;
    }
    public void PlayOrPause(string chat, string id) => Calls.Add($"play {id}");
    public void PlayFrom(string chat, string id, double fraction) => Calls.Add($"play {id} from {fraction}");
    public PlaybackState Playback() => Now;

    /// <summary>Offers everyone while what is typed after the "@" before the cursor starts their name.</summary>
    public MentionSuggestions? MentionSuggestions(string chat, string text, uint cursor)
    {
        var before = text[..(int)cursor];
        var at = before.LastIndexOf('@');
        if (at < 0) return null;
        MentionCandidate[] found = [.. People.Where(p => p.Name.StartsWith(before[(at + 1)..], StringComparison.Ordinal))];
        return found.Length == 0 ? null : new MentionSuggestions((uint)at, found);
    }
    public void SendText(string chat, string text, MentionItem[] mentions, string? replyTo, bool linkPreview) =>
        Calls.Add($"text {text} to {chat}, reply {replyTo ?? "-"}, preview {linkPreview}{Tagged(mentions)}");
    public void SendFiles(string chat, string[] paths, string caption, MentionItem[] mentions, string? replyTo) =>
        Calls.Add($"files {string.Join(' ', paths)} caption {caption}, reply {replyTo ?? "-"}{Tagged(mentions)}");
    public DraftLink? ComposerLink(string chat, string text, bool fetch) => text.Length == 0 ? null : DraftLink;
    public void EditMessage(string chat, string id, string text, MentionItem[] mentions) => Calls.Add($"edit {id} {text}{Tagged(mentions)}");
    public void ToggleReaction(string chat, string id, string emoji) => Calls.Add($"react {id} {emoji}");
    public string[] QuickReactions() => ["👍", "🙏"];
    public EmojiGroup[] Emojis(string query) => [];
    public void DeleteForEveryone(string chat, string id) => Calls.Add($"delete {id} for everyone");
    public void DeleteForMe(string chat, string id) => Calls.Add($"delete {id} for me");

    public string? VoiceRecord()
    {
        if (VoiceError == null) Recording = new(true, false, false, 0, 0);
        return VoiceError;
    }
    public string? VoicePause()
    {
        Recording = Recording with { Paused = true };
        return null;
    }
    public void VoiceDiscard()
    {
        Calls.Add("discard voice");
        Recording = new(false, false, false, 0, 0);
    }
    public void VoicePreviewToggle() { }
    public void VoicePreviewFrom(double fraction) { }
    public string? VoiceSend(string chat, string? replyTo)
    {
        Calls.Add($"voice, reply {replyTo ?? "-"}");
        Recording = new(false, false, false, 0, 0);
        return VoiceError;
    }
    public RecordingState VoiceState() => Recording;

    static string Tagged(MentionItem[] mentions) => string.Concat(mentions.Select(m => $" @{m.Id}"));
}
