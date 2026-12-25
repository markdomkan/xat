import Foundation

@testable import Xat
@testable import XatCore

/// Stands in for the core: answers with what each test sets and writes down what it is asked.
/// Only used from the main actor.
final class FakeCore: WaCoreProtocol, @unchecked Sendable {
    var currentStatus = CoreStatus.connected
    var chatList: [ChatItem] = []
    var canAttach = true
    var messageList: [MessageItem] = []
    var link: DraftLink?
    var people: [MentionCandidate] = []
    var files: [FileItem] = []
    var notifications = NotificationChanges(remove: [], show: [])
    var voiceError: String?
    var recording = RecordingState(active: false, paused: false, seconds: 0, level: 0)
    var calls: [String] = []

    func accounts() -> [AccountItem] { [AccountItem(channel: "whatsapp", status: currentStatus)] }
    func version() -> String { "1.2.3" }
    func logOut(channel: String) { calls.append("log out of \(channel)") }
    func newQr(channel: String) { calls.append("new qr for \(channel)") }
    func chats(query: String) -> [ChatItem] {
        chatList.filter { query.isEmpty || $0.name.localizedCaseInsensitiveContains(query) }
    }
    func chatHeader(jid: String) -> ChatHeader {
        ChatHeader(name: jid, subtitle: "", avatarPath: nil, isGroup: false, canAttach: canAttach)
    }
    func messages(jid: String) -> [MessageItem] { messageList }
    func openChat(jid: String) { calls.append("open \(jid)") }
    func setForeground(foreground: Bool) { calls.append("foreground \(foreground)") }
    func requestAvatar(jid: String) { calls.append("avatar \(jid)") }
    func takeNotifications() -> NotificationChanges {
        defer { notifications = NotificationChanges(remove: [], show: []) }
        return notifications
    }
    func takeToast() -> String? { nil }
    func save() {}

    func messageSeen(jid: String, id: String) { calls.append("seen \(id)") }
    func openFile(jid: String, id: String) { calls.append("file \(id)") }
    func transcribe(jid: String, id: String) { calls.append("transcribe \(id)") }
    func takeFilesToOpen(jid: String) -> [FileItem] {
        defer { files = [] }
        return files
    }
    func playOrPause(jid: String, id: String) { calls.append("play \(id)") }
    func playFrom(jid: String, id: String, fraction: Double) { calls.append("play \(id) from \(fraction)") }
    func playback() -> PlaybackState { PlaybackState(playingId: nil, paused: false, position: 0, duration: 0) }

    /// Offers everyone while the draft ends in "@" or what is typed after it starts their name.
    func mentionSuggestions(jid: String, text: String, cursor: UInt32) -> MentionSuggestions? {
        let before = String(decoding: text.utf16.prefix(Int(cursor)), as: UTF16.self)
        guard let at = before.lastIndex(of: "@") else { return nil }
        let typed = before[before.index(after: at)...]
        let found = people.filter { $0.name.hasPrefix(typed) }
        return found.isEmpty ? nil : MentionSuggestions(start: UInt32(before[..<at].utf16.count), people: found)
    }
    func sendText(jid: String, text: String, mentions: [MentionItem], replyTo: String?, linkPreview: Bool) {
        calls.append("text \(text) to \(jid), reply \(replyTo ?? "-"), preview \(linkPreview)\(tagged(mentions))")
    }
    func sendFiles(jid: String, paths: [String], caption: String, mentions: [MentionItem], replyTo: String?) {
        let files = paths.joined(separator: " ")
        calls.append("files \(files) caption \(caption), reply \(replyTo ?? "-")\(tagged(mentions))")
    }
    func composerLink(jid: String, text: String, fetch: Bool) -> DraftLink? { text.isEmpty ? nil : link }
    func editMessage(jid: String, id: String, text: String, mentions: [MentionItem]) {
        calls.append("edit \(id) \(text)\(tagged(mentions))")
    }
    private func tagged(_ mentions: [MentionItem]) -> String {
        mentions.map { " @\($0.jid)" }.joined()
    }
    func toggleReaction(jid: String, id: String, emoji: String) { calls.append("react \(id) \(emoji)") }
    func quickReactions() -> [String] { ["👍", "🙏"] }
    func emojis(query: String) -> [EmojiGroup] {
        calls.append("emojis \(query)")
        return []
    }
    func deleteForEveryone(jid: String, id: String) { calls.append("delete \(id) for everyone") }
    func deleteForMe(jid: String, id: String) { calls.append("delete \(id) for me") }

    func voiceRecord() -> String? {
        if voiceError == nil { recording.active = true }
        return voiceError
    }
    func voicePause() -> String? {
        recording.paused = true
        return nil
    }
    func voiceDiscard() {
        calls.append("discard voice")
        recording.active = false
    }
    func voicePreviewToggle() {}
    func voicePreviewFrom(fraction: Double) {}
    func voiceSend(jid: String, replyTo: String?) -> String? {
        calls.append("voice, reply \(replyTo ?? "-")")
        recording.active = false
        return voiceError
    }
    func voiceState() -> RecordingState { recording }
}

let ana = "34600000001@s.whatsapp.net"

func message(
    _ id: String, _ text: String = "hi", ts: Int64 = 0, fromMe: Bool = false, sender: String? = nil,
    deleted: Bool = false, edited: Bool = false, sending: Bool = false, reactions: [ReactionItem] = []
) -> MessageItem {
    MessageItem(
        id: id, fromMe: fromMe, senderName: sender, senderJid: nil, senderColor: 0, senderAvatarPath: nil,
        text: text, mentions: [], summary: text, ts: ts, edited: edited, deleted: deleted, sending: sending, media: nil,
        canReply: !deleted && !sending, canEdit: false, canDeleteForEveryone: false, quote: nil, link: nil,
        canReact: !deleted && !sending, reactions: reactions)
}

func chat(_ jid: String, unread: UInt32 = 0) -> ChatItem {
    ChatItem(jid: jid, name: jid, preview: "", lastTs: 0, unread: unread, avatarPath: nil, isGroup: false)
}
