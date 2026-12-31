using uniffi.xat_core;

namespace Xat.Tests;

/// <summary>Chats and messages to change with `with` in each test.</summary>
static class Sample
{
    public const string Ana = "ana-id";
    /// <summary>2026-01-10 12:00 UTC.</summary>
    public const long Noon = 1_768_046_400;

    public static AccountItem Account(string channel = "channel", CoreStatus? status = null) =>
        new(channel, channel, 0, "", "", [], status ?? new CoreStatus.Connected(), "", "");

    public static MessageItem Message(string id, string text = "hi") => new(
        Id: id, FromMe: false, SenderName: null, SenderId: null, SenderColor: 0, SenderAvatarPath: null,
        Text: text, Mentions: [], Summary: text, Ts: Noon, Edited: false, Deleted: false, Sending: false, Media: null,
        CanReply: true, CanEdit: false, CanDeleteForEveryone: false, Quote: null, Link: null, CanReact: true, Reactions: []);

    public static MessageItem Voice(string id) => Message(id, "") with { Media = Media(MediaType.Voice) };

    public static MediaItem Media(MediaType kind) => new(
        Kind: kind, FileName: null, Size: 0, Width: 0, Height: 0, Seconds: 5, ThumbPath: null, Waveform: [], LocalPath: null,
        Downloading: false, Reuploading: false, Failed: false, Transcript: null, Transcribing: null, Transcribe: null);

    public static ChatItem Chat(string id, uint unread = 0) => new(id, id, "", 0, unread, null, false, null);
}
