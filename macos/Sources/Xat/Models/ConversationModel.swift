import Observation
import XatCore

/// The messages of the open chat, and what can be done with them.
@MainActor
@Observable
final class ConversationModel {
    private static let highlightDuration = Duration.seconds(1.4)

    let swipe = SwipeModel()
    /// The emojis to offer first.
    let quickReactions: [String]

    private(set) var header: ChatHeader?
    private(set) var messages: [MessageItem] = []
    /// Message to scroll to (tapping a quote) and the one briefly highlighted after the jump.
    private(set) var jumpTarget: String?
    private(set) var highlighted: String?

    private let core: any CoreProtocol
    private let openChat: OpenChat
    private let composer: ComposerModel
    private let toast: ToastModel

    init(core: any CoreProtocol, openChat: OpenChat, composer: ComposerModel, toast: ToastModel) {
        self.core = core
        self.openChat = openChat
        self.composer = composer
        self.toast = toast
        quickReactions = core.quickReactions()
    }

    func refresh() {
        guard let chat = openChat.id else {
            header = nil
            messages = []
            return
        }
        header = core.chatHeader(chat: chat)
        let fresh = core.messages(chat: chat)
        if fresh != messages { messages = fresh }
    }

    var isGroup: Bool { header?.isGroup ?? false }

    /// Whether files and voice messages can be sent to this chat.
    var canAttach: Bool { header?.canAttach ?? false }

    // MARK: Jumping to a message

    /// Scroll to the quoted message and flash it, like WhatsApp does.
    func jump(to id: String) {
        guard messages.contains(where: { $0.id == id }) else {
            toast.show(t(.originalNotLoaded))
            return
        }
        jumpTarget = id
        highlighted = id
        Task {
            try? await Task.sleep(for: Self.highlightDuration)
            if highlighted == id { highlighted = nil }
        }
    }

    func jumped() {
        jumpTarget = nil
    }

    // MARK: Replying

    /// Reply to the newest message that can be answered.
    func replyToLast() {
        if let message = messages.last(where: \.canReply) { composer.startReply(to: message) }
    }

    /// Reply to a message after swiping it.
    func reply(to id: String) {
        if let message = messages.first(where: { $0.id == id && $0.canReply }) { composer.startReply(to: message) }
    }

    func canReply(to id: String) -> Bool {
        messages.contains { $0.id == id && $0.canReply }
    }

    // MARK: Deleting

    func deleteForEveryone(_ message: MessageItem) {
        if let chat = openChat.id { core.deleteForEveryone(chat: chat, id: message.id) }
    }

    func deleteForMe(_ message: MessageItem) {
        if let chat = openChat.id { core.deleteForMe(chat: chat, id: message.id) }
    }

    // MARK: Reactions

    /// React with an emoji, or remove the reaction if it already is that one.
    func react(to message: MessageItem, with emoji: String) {
        if let chat = openChat.id { core.toggleReaction(chat: chat, id: message.id, emoji: emoji) }
    }

    /// The emojis whose name contains the text, or all of them.
    func emojis(matching text: String) -> [EmojiGroup] {
        core.emojis(query: text)
    }
}

extension MessageItem {
    func isMyReaction(_ emoji: String) -> Bool { reactions.contains { $0.mine && $0.emoji == emoji } }
}
