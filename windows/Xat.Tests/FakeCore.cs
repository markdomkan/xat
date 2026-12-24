using System;
using System.Collections.Generic;
using System.Linq;
using uniffi.xat_core;
using Xat.ViewModels;

namespace Xat.Tests;

/// Stands in for the core: answers with what each test sets and writes down what it is asked.
sealed class FakeCore : IWaCore
{
    public CoreStatus CurrentStatus = new CoreStatus.Connected();
    public ChatItem[] ChatList = [];
    public MessageItem[] MessageList = [];
    public DraftLink? Link;
    public MentionCandidate[] People = [];
    public FileItem[] Files = [];
    public NotificationChanges Notifications = new([], []);
    public string? VoiceError;
    public RecordingState Recording = new(false, false, 0, 0);
    public PlaybackState Now = new(null, false, 0, 0);
    public readonly List<string> Calls = [];

    public AccountItem[] Accounts() => [new("whatsapp", CurrentStatus)];
    public string Version() => "1.2.3";
    public void LogOut(string channel) => Calls.Add($"log out of {channel}");
    public void NewQr(string channel) => Calls.Add($"new qr for {channel}");
    public ChatItem[] Chats(string query) => [.. ChatList.Where(c => c.Name.Contains(query, StringComparison.OrdinalIgnoreCase))];
    public ChatHeader ChatHeader(string jid) => new(jid, "", null, false, true);
    public MessageItem[] Messages(string jid) => MessageList;
    public void OpenChat(string jid) => Calls.Add($"open {jid}");
    public void SetForeground(bool foreground) => Calls.Add($"foreground {foreground}");
    public void RequestAvatar(string jid) => Calls.Add($"avatar {jid}");
    public NotificationChanges TakeNotifications()
    {
        var changes = Notifications;
        Notifications = new([], []);
        return changes;
    }
    public string? TakeToast() => null;
    public void Save() { }

    public void MessageSeen(string jid, string id) => Calls.Add($"seen {id}");
    public void OpenFile(string jid, string id) => Calls.Add($"file {id}");
    public void Transcribe(string jid, string id) => Calls.Add($"transcribe {id}");
    public FileItem[] TakeFilesToOpen(string jid)
    {
        var files = Files;
        Files = [];
        return files;
    }
    public void PlayOrPause(string jid, string id) => Calls.Add($"play {id}");
    public void PlayFrom(string jid, string id, double fraction) => Calls.Add($"play {id} from {fraction}");
    public PlaybackState Playback() => Now;

    /// Offers everyone while what is typed after the "@" before the cursor starts their name.
    public MentionSuggestions? MentionSuggestions(string jid, string text, uint cursor)
    {
        var before = text[..(int)cursor];
        var at = before.LastIndexOf('@');
        if (at < 0) return null;
        MentionCandidate[] found = [.. People.Where(p => p.Name.StartsWith(before[(at + 1)..], StringComparison.Ordinal))];
        return found.Length == 0 ? null : new MentionSuggestions((uint)at, found);
    }
    public void SendText(string jid, string text, MentionItem[] mentions, string? replyTo, bool linkPreview) =>
        Calls.Add($"text {text} to {jid}, reply {replyTo ?? "-"}, preview {linkPreview}{Tagged(mentions)}");
    public void SendFiles(string jid, string[] paths, string caption, MentionItem[] mentions, string? replyTo) =>
        Calls.Add($"files {string.Join(' ', paths)} caption {caption}, reply {replyTo ?? "-"}{Tagged(mentions)}");
    static string Tagged(MentionItem[] mentions) => string.Concat(mentions.Select(m => $" @{m.Jid}"));
    public DraftLink? ComposerLink(string jid, string text, bool fetch) => text.Length == 0 ? null : Link;
    public void EditMessage(string jid, string id, string text, MentionItem[] mentions) => Calls.Add($"edit {id} {text}{Tagged(mentions)}");
    public void ToggleReaction(string jid, string id, string emoji) => Calls.Add($"react {id} {emoji}");
    public string[] QuickReactions() => ["👍", "🙏"];
    public EmojiGroup[] Emojis(string query) => [];
    public void DeleteForEveryone(string jid, string id) => Calls.Add($"delete {id} for everyone");
    public void DeleteForMe(string jid, string id) => Calls.Add($"delete {id} for me");

    public string? VoiceRecord()
    {
        if (VoiceError == null) Recording = new(true, false, 0, 0);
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
        Recording = new(false, false, 0, 0);
    }
    public void VoicePreviewToggle() { }
    public void VoicePreviewFrom(double fraction) { }
    public string? VoiceSend(string jid, string? replyTo)
    {
        Calls.Add($"voice, reply {replyTo ?? "-"}");
        Recording = new(false, false, 0, 0);
        return VoiceError;
    }
    public RecordingState VoiceState() => Recording;
}

sealed class PlainRows : IRowFactory
{
    public ChatRow Chat(ChatItem item) => new(item);
    public MessageRow Message(MessageItem item, bool firstOfDay, bool isGroup) => new(item, firstOfDay, isGroup);
}

sealed class FakeNotifier : INotifier
{
    public readonly List<string> Calls = [];

    public void Remove(string jid) => Calls.Add($"remove {jid}");
    public void Show(NotificationItem item) => Calls.Add($"show {item.Text}");
}

static class Sample
{
    public const string Ana = "34600000001@s.whatsapp.net";
    /// 2026-01-10 12:00 UTC.
    public const long Noon = 1_768_046_400;

    public static MessageItem Message(string id, string text = "hi", long ts = Noon, bool deleted = false, bool sending = false, MediaItem? media = null, ReactionItem[]? reactions = null) =>
        new(id, false, null, null, 0, null, text, [], text, ts, false, deleted, sending, media, !deleted && !sending, false, false, null, null, !deleted && !sending, reactions ?? []);

    public static MediaItem Media(MediaType kind, uint width = 0, uint height = 0, byte[]? waveform = null) =>
        new(kind, null, 0, width, height, 5, null, waveform ?? [], null, false, false, false, null, null, null);

    public static ChatItem Chat(string jid, uint unread = 0) => new(jid, jid, "", 0, unread, null, false);
}
