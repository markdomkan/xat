import Observation
import XatCore

/// The preview card of the first link in the draft, sent with the message unless dismissed.
@MainActor
@Observable
final class DraftLinkModel {
    private static let typingPause = Duration.milliseconds(600)

    private(set) var card: DraftLink?
    /// The text where the link is. `nil` when what is being written has no card.
    var text: String? { didSet { if text != oldValue { refresh() } } }

    /// Link whose card the user closed with ✕; it goes out as plain text.
    private var dismissed: String?
    private var fetching: Task<Void, Never>?
    private let core: any CoreProtocol
    private let openChat: OpenChat

    init(core: any CoreProtocol, openChat: OpenChat) {
        self.core = core
        self.openChat = openChat
    }

    func startOver() {
        dismissed = nil
        card = nil
    }

    /// Build the preview after a short pause in typing, like WhatsApp, not on every key.
    func typed(_ text: String?) {
        fetching?.cancel()
        self.text = text
        guard text != nil, card == nil || card?.loading == true else { return }
        fetching = Task {
            try? await Task.sleep(for: Self.typingPause)
            if !Task.isCancelled { refresh(fetch: true) }
        }
    }

    func refresh() {
        refresh(fetch: false)
    }

    private func refresh(fetch: Bool) {
        var fresh = text.flatMap { find(in: $0, fetch: fetch) }
        if let link = fresh?.link, link == dismissed { fresh = nil }
        if fresh != card { card = fresh }
    }

    private func find(in text: String, fetch: Bool) -> DraftLink? {
        openChat.id.flatMap { core.composerLink(chat: $0, text: text, fetch: fetch) }
    }

    /// ✕ on the card: send this link without a preview.
    func dismiss() {
        dismissed = card?.link
        card = nil
    }

    /// Whether this text, about to be sent, goes with its card.
    func isWanted(in text: String) -> Bool {
        dismissed == nil || find(in: text, fetch: false)?.link != dismissed
    }
}
