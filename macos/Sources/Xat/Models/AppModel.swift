import Foundation
import Observation
import XatCore

/// What the window shows: the connection, the chats and the open conversation.
@MainActor
@Observable
final class AppModel {
    let composer: ComposerModel
    let voice: VoiceModel
    let swipe = SwipeModel()

    private(set) var status: CoreStatus = .starting
    /// The channel of the account. The app shows only one for now.
    private var channel = ""
    private(set) var chats: [ChatItem] = []
    var search = "" { didSet { refreshChats() } }
    var selected: String? { didSet { if selected != oldValue { chatChanged() } } }
    private(set) var header: ChatHeader?
    private(set) var messages: [MessageItem] = []
    private(set) var playback = PlaybackState(playingId: nil, paused: false, position: 0, duration: 0)
    private(set) var toast: String?

    /// Message to scroll to (tapping a quote) and the one briefly highlighted after the jump.
    var jumpTarget: String?
    private(set) var highlighted: String?
    /// The emojis to offer first.
    let quickReactions: [String]
    let version: String
    /// Photo or video shown in Quick Look.
    var preview: URL?

    private let core: any WaCoreProtocol
    private let notifier: (any Notifier)?
    /// Opens a document with its app.
    private let openDocument: (URL) -> Void

    init(core: any WaCoreProtocol, notifier: (any Notifier)? = nil, openDocument: @escaping (URL) -> Void) {
        self.core = core
        self.notifier = notifier
        self.openDocument = openDocument
        quickReactions = core.quickReactions()
        version = core.version()
        composer = ComposerModel(core: core)
        voice = VoiceModel(core: core)
        refresh()
    }

    /// The model of the real account.
    static func live(notifier: (any Notifier)?, openDocument: @escaping (URL) -> Void) -> AppModel {
        let listener = ChangeListener()
        let model = AppModel(core: WaCore(listener: listener), notifier: notifier, openDocument: openDocument)
        listener.connect { [weak model] in model?.refresh() }
        // Whatever changed before connecting.
        model.refresh()
        return model
    }

    /// New pairing codes, after the last ones expired.
    func newQr() { core.newQr(channel: channel) }

    /// Unread total for the Dock icon, like Messages.
    var badge: String {
        let unread = chats.reduce(0) { $0 + Int($1.unread) }
        return unread == 0 ? "" : unread > 99 ? "99+" : String(unread)
    }

    func refresh() {
        let wasConnected = status == .connected
        if let account = core.accounts().first {
            channel = account.channel
            status = account.status
        }
        switch status {
        case .qr, .loggedOut: forgetAccount()
        default: break
        }
        // The chat restored at launch was opened before the connection; open it again so the
        // core can do what needs the phone (e.g. fetching missing reply quotes).
        if !wasConnected, status == .connected, let jid = selected { core.openChat(jid: jid) }
        refreshChats()
        if let jid = selected {
            header = core.chatHeader(jid: jid)
            let fresh = core.messages(jid: jid)
            if fresh != messages { messages = fresh }
            // Viewing the chat: keep it marked as read (the core waits until Xat is in front).
            if chats.first(where: { $0.jid == jid })?.unread ?? 0 > 0 { core.openChat(jid: jid) }
            for file in core.takeFilesToOpen(jid: jid) { open(file) }
        } else {
            header = nil
            messages = []
        }
        composer.refreshLink()
        composer.refreshMentions()
        playback = core.playback()
        voice.refresh()
        notifier?.apply(core.takeNotifications())
        if let text = core.takeToast() { show(text) }
    }

    /// Nothing of the last account stays on screen for the next one.
    private func forgetAccount() {
        if selected != nil { selected = nil }
        if !search.isEmpty { search = "" }
        preview = nil
    }

    private func refreshChats() {
        let fresh = core.chats(query: search)
        if fresh != chats { chats = fresh }
    }

    private func chatChanged() {
        composer.chat = selected
        voice.discardIfActive()
        if let jid = selected { core.openChat(jid: jid) }
        refresh()
    }

    func show(_ text: String) {
        toast = text
        Task {
            try? await Task.sleep(for: .seconds(4))
            if toast == text { toast = nil }
        }
    }

    /// Others see the user online only while Xat is in front.
    func setForeground(_ foreground: Bool) {
        core.setForeground(foreground: foreground)
    }

    func requestAvatar(_ jid: String) {
        core.requestAvatar(jid: jid)
    }

    // MARK: Account

    /// There is an account to log out of.
    var canLogOut: Bool {
        switch status {
        case .syncing, .connected, .disconnected: true
        case .starting, .qr, .qrExpired, .loggedOut: false
        }
    }

    /// What logging out does, to confirm it. Offline, the phone can't be told.
    var logOutWarning: String {
        guard case .disconnected = status else { return t(.logOutWarning) }
        return t(.logOutWarning) + " " + t(.logOutOffline)
    }

    func logOut() {
        core.logOut(channel: channel)
    }

    // MARK: Messages

    /// Scroll to the quoted message and flash it, like WhatsApp does.
    func jump(to id: String) {
        guard messages.contains(where: { $0.id == id }) else {
            show(t(.originalNotLoaded))
            return
        }
        jumpTarget = id
        highlighted = id
        Task {
            try? await Task.sleep(for: .seconds(1.4))
            if highlighted == id { highlighted = nil }
        }
    }

    /// Whether files and voice messages can be sent to this chat.
    var canAttach: Bool { header?.canAttach ?? false }

    /// Reply to the newest message that can be answered.
    func replyToLast() {
        if let message = messages.last(where: \.canReply) { composer.startReply(message) }
    }

    /// Reply to a message after swiping it.
    func reply(to id: String) {
        if let message = messages.first(where: { $0.id == id && $0.canReply }) { composer.startReply(message) }
    }

    func canReply(to id: String) -> Bool {
        messages.contains { $0.id == id && $0.canReply }
    }

    func delete(_ message: MessageItem, forEveryone: Bool) {
        guard let jid = selected else { return }
        if forEveryone {
            core.deleteForEveryone(jid: jid, id: message.id)
        } else {
            core.deleteForMe(jid: jid, id: message.id)
        }
    }

    // MARK: Reactions

    /// React with an emoji, or remove the reaction if it already is that one.
    func react(to message: MessageItem, with emoji: String) {
        if let jid = selected { core.toggleReaction(jid: jid, id: message.id, emoji: emoji) }
    }

    /// The emojis whose name contains the text, or all of them.
    func emojis(matching text: String) -> [EmojiGroup] {
        core.emojis(query: text)
    }

    // MARK: Media

    func seen(_ message: MessageItem) {
        if let jid = selected { core.messageSeen(jid: jid, id: message.id) }
    }

    /// Open the file of a message; the core downloads it first if needed.
    func openFile(_ message: MessageItem) {
        if let jid = selected { core.openFile(jid: jid, id: message.id) }
    }

    /// Write down what an audio says.
    func transcribe(_ message: MessageItem) {
        if let jid = selected { core.transcribe(jid: jid, id: message.id) }
    }

    private func open(_ file: FileItem) {
        let url = URL(fileURLWithPath: file.path)
        if file.kind == .document { openDocument(url) } else { preview = url }
    }

    func togglePlay(_ message: MessageItem) {
        if let jid = selected { core.playOrPause(jid: jid, id: message.id) }
    }

    /// Seek within a message; starts it first if another one (or none) is playing.
    func seek(_ message: MessageItem, to fraction: Double) {
        if let jid = selected { core.playFrom(jid: jid, id: message.id, fraction: fraction) }
    }

    // MARK: Voice notes

    func recordVoice() {
        if let error = voice.record() { show(error) }
    }

    func pauseVoice() {
        if let error = voice.pause() { show(error) }
    }

    func sendVoice() {
        guard let jid = selected else { return }
        if let error = voice.send(to: jid, replyingTo: composer.replyingTo?.id) {
            show(error)
        } else {
            composer.cancelReply()
        }
    }
}

extension MessageItem {
    func isMyReaction(_ emoji: String) -> Bool { reactions.contains { $0.mine && $0.emoji == emoji } }
}
