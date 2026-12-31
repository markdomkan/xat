import Foundation
import Observation
import XatCore

/// Everything the app shows, and what one part of it changes in the others.
@MainActor
@Observable
final class AppModel {
    let accounts: AccountsModel
    let chatList: ChatListModel
    let conversation: ConversationModel
    let files: FilesModel
    let composer: ComposerModel
    let voice: VoiceModel
    let player: PlayerModel
    let toast: ToastModel
    let news: NewsModel
    let version: String

    /// The open chat.
    var selected: String? {
        get { openChat.id }
        set {
            guard newValue != openChat.id else { return }
            openChat.id = newValue
            chatChanged()
        }
    }

    private let core: any CoreProtocol
    private let notifier: (any Notifier)?
    private let openChat = OpenChat()

    init(core: any CoreProtocol, notifier: (any Notifier)? = nil, openDocument: @escaping (URL) -> Void) {
        self.core = core
        self.notifier = notifier
        version = core.version()
        toast = ToastModel()
        news = NewsModel(core: core)
        accounts = AccountsModel(core: core)
        chatList = ChatListModel(core: core)
        composer = ComposerModel(core: core, openChat: openChat)
        conversation = ConversationModel(core: core, openChat: openChat, composer: composer, toast: toast)
        files = FilesModel(core: core, openChat: openChat, openDocument: openDocument)
        voice = VoiceModel(core: core, openChat: openChat, toast: toast)
        player = PlayerModel(core: core, openChat: openChat)
        refresh()
    }

    /// The model of the real account.
    static func live(notifier: (any Notifier)?, openDocument: @escaping (URL) -> Void) -> AppModel {
        let listener = ChangeListener()
        let model = AppModel(core: Core(listener: listener), notifier: notifier, openDocument: openDocument)
        listener.connect { [weak model] in model?.refresh() }
        // Whatever changed before connecting.
        model.refresh()
        return model
    }

    /// Take from the core what it has now.
    func refresh() {
        let hasJustConnected = accounts.refresh()
        if accounts.isWaitingToLink { chatList.startOver() }
        if let selected, let channel = core.channelOf(chat: selected), accounts.isUnlinked(channel) { forgetChat() }
        chatList.refresh()
        if let selected, hasJustConnected || core.hasUnread(chat: selected) {
            // A chat opened before the connection is opened again, so the core can do what needs the
            // phone. One on screen stays read: the core waits until Xat is in front.
            core.openChat(chat: selected)
        }
        conversation.refresh()
        files.refresh()
        composer.refresh()
        player.refresh()
        voice.refresh()
        news.refresh()
        notifier?.apply(core.takeNotifications())
        if let text = core.takeToast() { toast.show(text) }
    }

    /// It is in the list once something is sent.
    func start(_ chat: NewChat) {
        chatList.search = ""
        selected = chat.id
    }

    /// Others see the user online only while Xat is in front.
    func setForeground(_ foreground: Bool) {
        core.setForeground(foreground: foreground)
    }

    func requestAvatar(of id: String) {
        core.requestAvatar(id: id)
    }

    /// Send the voice note, as an answer if one was being written.
    func sendVoice() {
        if voice.send(replyingTo: composer.replyingTo?.id) { composer.cancelReply() }
    }

    /// Nothing of an account stays on screen when it goes.
    private func forgetChat() {
        selected = nil
        files.preview = nil
    }

    private func chatChanged() {
        composer.startOver()
        voice.discardIfActive()
        if let selected { core.openChat(chat: selected) }
        refresh()
    }
}
