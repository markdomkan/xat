import Foundation

@testable import XatCore

// Invented chats and messages.

let ana = "ana"

/// `change` sets what matters to the test.
func message(_ id: String, _ text: String = "hi", change: (inout MessageItem) -> Void = { _ in }) -> MessageItem {
    var message = MessageItem(
        id: id, fromMe: false, senderName: nil, senderId: nil, senderColor: 0, senderAvatarPath: nil, text: text,
        mentions: [], summary: text, ts: 0, edited: false, deleted: false, sending: false, media: nil, canReply: true,
        canEdit: false, canDeleteForEveryone: false, quote: nil, link: nil, canReact: true, reactions: [])
    change(&message)
    if message.deleted || message.sending {
        message.canReply = false
        message.canReact = false
    }
    return message
}

func account(_ channel: String = "channel", _ status: CoreStatus = .connected) -> AccountItem {
    AccountItem(
        channel: channel, name: channel, color: 0, summary: "", linkTitle: "", linkSteps: [], status: status,
        statusText: "", logOutWarning: "")
}

func chat(_ id: String, unread: UInt32 = 0) -> ChatItem {
    ChatItem(id: id, name: id, preview: "", lastTs: 0, unread: unread, avatarPath: nil, isGroup: false, mark: nil)
}

func media(_ kind: MediaType, change: (inout MediaItem) -> Void = { _ in }) -> MediaItem {
    var media = MediaItem(
        kind: kind, fileName: nil, size: 1_200_000, width: 1600, height: 1200, seconds: 42, thumbPath: nil,
        waveform: Data([10, 60, 100, 30]), localPath: nil, downloading: false, reuploading: false, failed: false,
        transcript: nil, transcribing: nil, transcribe: nil)
    change(&media)
    return media
}
