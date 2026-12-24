import Foundation
import Observation
import XatCore

/// The message being written: a new one, a reply or an edit.
@MainActor
@Observable
final class ComposerModel {
    /// The open chat. Changing it starts from scratch.
    var chat: String? { didSet { if chat != oldValue { clear() } } }
    var draft = "" {
        didSet {
            if draft != oldValue { draftChanged() }
        }
    }
    /// The cursor in the draft, in UTF-16 units; `nil` when it is at the end.
    var cursor: Int? { didSet { if cursor != oldValue { refreshMentions() } } }
    /// Who can be tagged by the `@` being typed, and which of them Return picks.
    private(set) var suggestions: MentionSuggestions?
    private(set) var selectedSuggestion = 0
    /// Where the text box has to put its cursor, after picking someone.
    private(set) var cursorMove: Int?
    var attachments: [URL] = [] { didSet { if attachments != oldValue { refreshLink() } } }
    private(set) var editing: MessageItem?
    /// The message the next text, file or voice note answers.
    private(set) var replyingTo: MessageItem?
    /// Preview card of the first link in the draft, sent with the message unless dismissed.
    private(set) var draftLink: DraftLink?

    /// The people picked for this draft. The core tags the ones still named in the text.
    private var mentions: [MentionItem] = []
    /// Where the `@` whose list the user closed with Esc is.
    private var dismissedMention: UInt32?
    /// Link whose card the user closed with ✕; it goes out as plain text.
    private var dismissedLink: String?
    private var linkTask: Task<Void, Never>?
    private let core: any WaCoreProtocol

    init(core: any WaCoreProtocol) {
        self.core = core
    }

    private var text: String { draft.trimmingCharacters(in: .whitespacesAndNewlines) }
    var canSend: Bool { !text.isEmpty || !attachments.isEmpty }

    func send() {
        guard let chat else { return }
        let text = text
        if let message = editing {
            if !text.isEmpty, text != message.text {
                core.editMessage(jid: chat, id: message.id, text: text, mentions: mentions)
            }
        } else if !attachments.isEmpty {
            core.sendFiles(
                jid: chat, paths: attachments.map(\.path), caption: text, mentions: mentions,
                replyTo: replyingTo?.id)
        } else if !text.isEmpty {
            let link = core.composerLink(jid: chat, text: text, fetch: false)?.link
            let wantsPreview = dismissedLink == nil || link != dismissedLink
            core.sendText(
                jid: chat, text: text, mentions: mentions, replyTo: replyingTo?.id, linkPreview: wantsPreview)
        } else {
            return
        }
        clear()
    }

    private func clear() {
        editing = nil
        replyingTo = nil
        attachments = []
        draft = ""
        cursor = nil
        mentions = []
        dismissedMention = nil
        suggestions = nil
        dismissedLink = nil
        draftLink = nil
    }

    // MARK: Editing and replying

    func startEdit(_ message: MessageItem) {
        editing = message
        replyingTo = nil
        attachments = []
        mentions = message.mentions
        cursor = nil
        draft = message.text
        draftLink = nil
    }

    func cancelEdit() {
        editing = nil
        mentions = []
        draft = ""
    }

    /// Answer a message: keeps whatever is already typed, like Messages and WhatsApp.
    func startReply(_ message: MessageItem) {
        if editing != nil { cancelEdit() }
        replyingTo = message
    }

    func cancelReply() {
        replyingTo = nil
    }

    // MARK: Mentions

    func refreshMentions() {
        var fresh: MentionSuggestions?
        if let chat, !draft.isEmpty {
            let end = UInt32(cursorInDraft)
            fresh = core.mentionSuggestions(jid: chat, text: draft, cursor: end)
        }
        if let start = fresh?.start, justPicked(at: Int(start)) { fresh = nil }
        if fresh?.start != dismissedMention { dismissedMention = nil } else { fresh = nil }
        guard fresh != suggestions else { return }
        // Keep the choice while only pictures change; typing starts again at the first one.
        if fresh?.people.map(\.jid) != suggestions?.people.map(\.jid) { selectedSuggestion = 0 }
        suggestions = fresh
    }

    /// Right after picking "Ana" nothing is being typed, though "Ana Maria" would fit too.
    private func justPicked(at start: Int) -> Bool {
        let typed = draft.utf16.prefix(cursorInDraft).dropFirst(start)
        return mentions.contains { typed.elementsEqual("@\($0.name) ".utf16) }
    }

    /// The cursor, never past the end: the draft may have changed since the box said where it was.
    private var cursorInDraft: Int { min(cursor ?? draft.utf16.count, draft.utf16.count) }

    func moveSuggestion(by step: Int) {
        guard let count = suggestions?.people.count else { return }
        selectedSuggestion = (selectedSuggestion + step + count) % count
    }

    func dismissSuggestions() {
        dismissedMention = suggestions?.start
        suggestions = nil
    }

    /// Put the name of this person, or of the selected one, in place of what was typed after the `@`.
    func mention(_ person: MentionCandidate? = nil) {
        guard let suggestions else { return }
        let person = person ?? suggestions.people[selectedSuggestion]
        let units = draft.utf16
        let start = units.index(units.startIndex, offsetBy: Int(suggestions.start))
        let end = units.index(units.startIndex, offsetBy: cursorInDraft)
        let tag = "@\(person.name) "
        mentions.append(MentionItem(jid: person.jid, name: person.name))
        draft.replaceSubrange(start..<end, with: tag)
        cursor = Int(suggestions.start) + tag.utf16.count
        cursorMove = cursor
    }

    func cursorMoved() { cursorMove = nil }

    // MARK: Link preview

    /// Build the preview after a short pause in typing, like WhatsApp, not on every key.
    private func draftChanged() {
        refreshMentions()
        linkTask?.cancel()
        refreshLink()
        guard editing == nil, attachments.isEmpty, draftLink == nil || draftLink?.loading == true else { return }
        linkTask = Task {
            try? await Task.sleep(for: .milliseconds(600))
            if !Task.isCancelled { refreshLink(fetch: true) }
        }
    }

    func refreshLink(fetch: Bool = false) {
        var fresh: DraftLink?
        if editing == nil, attachments.isEmpty, let chat {
            fresh = core.composerLink(jid: chat, text: draft, fetch: fetch)
        }
        if let link = fresh?.link, link == dismissedLink { fresh = nil }
        if fresh != draftLink { draftLink = fresh }
    }

    /// ✕ on the card: send this link without a preview.
    func dismissLink() {
        dismissedLink = draftLink?.link
        draftLink = nil
    }
}
