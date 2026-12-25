import Foundation
import Observation
import XatCore

/// The message being written: a new one, a reply or an edit.
@MainActor
@Observable
final class ComposerModel {
    let mentions: MentionsModel
    let link: DraftLinkModel

    var draft = "" { didSet { if draft != oldValue { draftChanged() } } }
    /// The cursor in the draft, in UTF-16 units; `nil` when it is at the end.
    var cursor: Int? { didSet { if cursor != oldValue { refreshMentions() } } }
    /// Where the text box has to put its cursor, after picking someone.
    private(set) var cursorMove: Int?
    var attachments: [URL] = [] { didSet { if attachments != oldValue { link.text = textWithLink } } }
    private(set) var editing: MessageItem?
    /// The message the next text, file or voice note answers.
    private(set) var replyingTo: MessageItem?

    private let core: any CoreProtocol
    private let openChat: OpenChat

    init(core: any CoreProtocol, openChat: OpenChat) {
        self.core = core
        self.openChat = openChat
        mentions = MentionsModel(core: core, openChat: openChat)
        link = DraftLinkModel(core: core, openChat: openChat)
    }

    func refresh() {
        link.refresh()
        refreshMentions()
    }

    func startOver() {
        editing = nil
        replyingTo = nil
        attachments = []
        draft = ""
        cursor = nil
        mentions.startOver()
        link.startOver()
    }

    private func draftChanged() {
        refreshMentions()
        link.typed(textWithLink)
    }

    /// Only a new text goes with a card.
    private var textWithLink: String? { editing == nil && attachments.isEmpty ? draft : nil }

    // MARK: Sending

    private var text: String { draft.trimmingCharacters(in: .whitespacesAndNewlines) }
    var canSend: Bool { !text.isEmpty || !attachments.isEmpty }

    func send() {
        guard let chat = openChat.id, canSend || editing != nil else { return }
        if let editing {
            sendEdit(of: editing, in: chat)
        } else if attachments.isEmpty {
            core.sendText(
                chat: chat, text: text, mentions: mentions.picked, replyTo: replyingTo?.id,
                linkPreview: link.isWanted(in: text))
        } else {
            core.sendFiles(
                chat: chat, paths: attachments.map(\.path), caption: text, mentions: mentions.picked,
                replyTo: replyingTo?.id)
        }
        startOver()
    }

    private func sendEdit(of message: MessageItem, in chat: String) {
        guard !text.isEmpty, text != message.text else { return }
        core.editMessage(chat: chat, id: message.id, text: text, mentions: mentions.picked)
    }

    // MARK: Editing and replying

    func startEdit(of message: MessageItem) {
        editing = message
        replyingTo = nil
        attachments = []
        mentions.startOver(with: message.mentions)
        cursor = nil
        draft = message.text
        link.text = textWithLink
    }

    func cancelEdit() {
        editing = nil
        mentions.startOver()
        draft = ""
    }

    /// Answer a message: keeps whatever is already typed, like Messages and WhatsApp.
    func startReply(to message: MessageItem) {
        if editing != nil { cancelEdit() }
        replyingTo = message
    }

    func cancelReply() {
        replyingTo = nil
    }

    // MARK: Mentions

    private func refreshMentions() {
        mentions.refresh(draft: draft, cursor: cursorInDraft)
    }

    /// The cursor, never past the end: the draft may have changed since the box said where it was.
    private var cursorInDraft: Int { min(cursor ?? draft.utf16.count, draft.utf16.count) }

    /// Put the name of this person, or of the selected one, in place of what was typed after the `@`.
    func mention(_ person: MentionCandidate? = nil) {
        guard let (start, tag) = mentions.pick(person) else { return }
        let units = draft.utf16
        let typed =
            units.index(units.startIndex, offsetBy: start)..<units.index(units.startIndex, offsetBy: cursorInDraft)
        draft.replaceSubrange(typed, with: tag)
        cursor = start + tag.utf16.count
        cursorMove = cursor
    }

    func cursorMoved() {
        cursorMove = nil
    }
}
