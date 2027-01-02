import Foundation

@testable import Xat
@testable import XatCore

/// Stands in for the core: answers with what each test sets and writes down what it is asked.
/// Only used from the main actor.
final class FakeCore: CoreProtocol, @unchecked Sendable {
    var accountList = [account()]
    var chatList: [ChatItem] = []
    /// Of the chats that are not from the first account.
    var chatChannels: [String: String] = [:]
    var filters: [ChannelFilter] = []
    var canAttach = true
    var messageList: [MessageItem] = []
    var link: DraftLink?
    var people: [MentionCandidate] = []
    var files: [FileItem] = []
    var notifications = NotificationChanges(remove: [], show: [])
    var voiceError: String?
    var recording = RecordingState(active: false, paused: false, previewing: false, seconds: 0, level: 0)
    var playing = PlaybackState(playingId: nil, paused: false, position: 0, duration: 0)
    var releases: [ReleaseItem] = []
    var calls: [String] = []

    func accounts() -> [AccountItem] { accountList }
    func version() -> String { "1.2.3" }
    func logOut(channel: String) { calls.append("log out of \(channel)") }
    func channelOf(chat: String) -> String? { chatChannels[chat] ?? "channel" }
    func link(channel: String) { calls.append("link \(channel)") }
    func submitLogin(channel: String, answers: [String]) {
        calls.append("submit \(answers.joined(separator: ", ")) to \(channel)")
    }
    func cancelLinking(channel: String) { calls.append("cancel linking \(channel)") }
    func chats(query: String, channel: String?) -> [ChatItem] {
        chatList.filter {
            (channel == nil || channelOf(chat: $0.id) == channel)
                && (query.isEmpty || $0.name.localizedCaseInsensitiveContains(query))
        }
    }
    var newChatList: [NewChat] = []
    func canStartChats() -> Bool { !newChatList.isEmpty }
    func newChats(query: String, channel: String?) -> [NewChat] {
        newChatList.filter { !query.isEmpty && $0.id.hasSuffix(query) }
    }
    func channelFilters() -> [ChannelFilter] { filters }
    func unreadChats() -> UInt32 { UInt32(chatList.count { $0.unread > 0 }) }
    func hasUnread(chat: String) -> Bool { chatList.contains { $0.id == chat && $0.unread > 0 } }
    func chatHeader(chat: String) -> ChatHeader {
        ChatHeader(name: chat, subtitle: "", avatarPath: nil, isGroup: false, canAttach: canAttach)
    }
    func messages(chat: String) -> [MessageItem] { messageList }
    func openChat(chat: String) { calls.append("open \(chat)") }
    func setForeground(foreground: Bool) { calls.append("foreground \(foreground)") }
    func requestAvatar(id: String) { calls.append("avatar \(id)") }
    func takeNotifications() -> NotificationChanges {
        defer { notifications = NotificationChanges(remove: [], show: []) }
        return notifications
    }
    func takeToast() -> String? { nil }
    func save() {}
    func news() -> [ReleaseItem] { releases }
    var publishedNews: [ReleaseItem] = []
    func recallNews() -> Bool {
        releases = publishedNews
        return !releases.isEmpty
    }
    func dismissNews() {
        calls.append("dismiss news")
        releases = []
    }

    func messageSeen(chat: String, id: String) { calls.append("seen \(id)") }
    func openFile(chat: String, id: String) { calls.append("file \(id)") }
    func transcribe(chat: String, id: String) { calls.append("transcribe \(id)") }
    func takeFilesToOpen(chat: String) -> [FileItem] {
        defer { files = [] }
        return files
    }
    func playOrPause(chat: String, id: String) { calls.append("play \(id)") }
    func playFrom(chat: String, id: String, fraction: Double) { calls.append("play \(id) from \(fraction)") }
    func playback() -> PlaybackState { playing }

    /// Offers everyone while the draft ends in "@" or what is typed after it starts their name.
    func mentionSuggestions(chat: String, text: String, cursor: UInt32) -> MentionSuggestions? {
        let before = String(decoding: text.utf16.prefix(Int(cursor)), as: UTF16.self)
        guard let at = before.lastIndex(of: "@") else { return nil }
        let typed = before[before.index(after: at)...]
        let found = people.filter { $0.name.hasPrefix(typed) }
        return found.isEmpty ? nil : MentionSuggestions(start: UInt32(before[..<at].utf16.count), people: found)
    }
    func sendText(chat: String, text: String, mentions: [MentionItem], replyTo: String?, linkPreview: Bool) {
        calls.append("text \(text) to \(chat), reply \(replyTo ?? "-"), preview \(linkPreview)\(tagged(mentions))")
    }
    func sendFiles(chat: String, paths: [String], caption: String, mentions: [MentionItem], replyTo: String?) {
        let files = paths.joined(separator: " ")
        calls.append("files \(files) caption \(caption), reply \(replyTo ?? "-")\(tagged(mentions))")
    }
    func composerLink(chat: String, text: String, fetch: Bool) -> DraftLink? { text.isEmpty ? nil : link }
    func editMessage(chat: String, id: String, text: String, mentions: [MentionItem]) {
        calls.append("edit \(id) \(text)\(tagged(mentions))")
    }
    private func tagged(_ mentions: [MentionItem]) -> String {
        mentions.map { " @\($0.id)" }.joined()
    }
    func toggleReaction(chat: String, id: String, emoji: String) { calls.append("react \(id) \(emoji)") }
    func quickReactions() -> [String] { ["👍", "🙏"] }
    func emojis(query: String) -> [EmojiGroup] {
        calls.append("emojis \(query)")
        return []
    }
    func deleteForEveryone(chat: String, id: String) { calls.append("delete \(id) for everyone") }
    func deleteForMe(chat: String, id: String) { calls.append("delete \(id) for me") }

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
    func voiceSend(chat: String, replyTo: String?) -> String? {
        calls.append("voice, reply \(replyTo ?? "-")")
        recording.active = false
        return voiceError
    }
    func voiceState() -> RecordingState { recording }
}
