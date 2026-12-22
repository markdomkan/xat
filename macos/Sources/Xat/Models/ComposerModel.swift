import Foundation
import Observation
import XatCore

/// The message being written: a new one, a reply or an edit.
@MainActor
@Observable
final class ComposerModel {
    /// The open chat. Changing it starts from scratch.
    var chat: String? { didSet { if chat != oldValue { clear() } } }
    var draft = "" { didSet { if draft != oldValue { draftChanged() } } }
    var attachments: [URL] = [] { didSet { if attachments != oldValue { refreshLink() } } }
    private(set) var editing: MessageItem?
    /// The message the next text, file or voice note answers.
    private(set) var replyingTo: MessageItem?
    /// Preview card of the first link in the draft, sent with the message unless dismissed.
    private(set) var draftLink: DraftLink?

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
            if !text.isEmpty, text != message.text { core.editMessage(jid: chat, id: message.id, text: text) }
        } else if !attachments.isEmpty {
            core.sendFiles(jid: chat, paths: attachments.map(\.path), caption: text, replyTo: replyingTo?.id)
        } else if !text.isEmpty {
            let link = core.composerLink(text: text, fetch: false)?.link
            let wantsPreview = dismissedLink == nil || link != dismissedLink
            core.sendText(jid: chat, text: text, replyTo: replyingTo?.id, linkPreview: wantsPreview)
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
        dismissedLink = nil
        draftLink = nil
    }

    // MARK: Editing and replying

    func startEdit(_ message: MessageItem) {
        editing = message
        replyingTo = nil
        attachments = []
        draft = message.text
        draftLink = nil
    }

    func cancelEdit() {
        editing = nil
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

    // MARK: Link preview

    /// Build the preview after a short pause in typing, like WhatsApp, not on every key.
    private func draftChanged() {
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
        if editing == nil, attachments.isEmpty, chat != nil {
            fresh = core.composerLink(text: draft, fetch: fetch)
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
