import Observation
import XatCore

/// The people tagged in the draft, and the list to choose them from.
@MainActor
@Observable
final class MentionsModel {
    /// Who can be tagged by the `@` being typed, and which of them Return picks.
    private(set) var suggestions: MentionSuggestions?
    private(set) var selectedIndex = 0
    /// The people picked for this draft. The core tags the ones still named in the text.
    private(set) var picked: [MentionItem] = []

    /// Where the `@` whose list the user closed with Esc is.
    private var dismissedStart: UInt32?
    private let core: any CoreProtocol
    private let openChat: OpenChat

    init(core: any CoreProtocol, openChat: OpenChat) {
        self.core = core
        self.openChat = openChat
    }

    func startOver(with people: [MentionItem] = []) {
        picked = people
        dismissedStart = nil
        suggestions = nil
    }

    /// `cursor` is in UTF-16 units.
    func refresh(draft: String, cursor: Int) {
        let fresh = found(in: draft, cursor: cursor)
        guard fresh != suggestions else { return }
        // Keep the choice while only pictures change; typing starts again at the first one.
        if fresh?.people.map(\.id) != suggestions?.people.map(\.id) { selectedIndex = 0 }
        suggestions = fresh
    }

    private func found(in draft: String, cursor: Int) -> MentionSuggestions? {
        guard let chat = openChat.id, !draft.isEmpty,
            let found = core.mentionSuggestions(chat: chat, text: draft, cursor: UInt32(cursor)),
            !isJustPicked(draft.utf16.prefix(cursor).dropFirst(Int(found.start)))
        else {
            dismissedStart = nil
            return nil
        }
        if found.start == dismissedStart { return nil }
        dismissedStart = nil
        return found
    }

    /// Right after picking "Ana" nothing is being typed, though "Ana Maria" would fit too.
    private func isJustPicked(_ typed: Substring.UTF16View) -> Bool {
        picked.contains { typed.elementsEqual(Self.tag(for: $0.name).utf16) }
    }

    func moveSelection(by step: Int) {
        guard let count = suggestions?.people.count else { return }
        selectedIndex = (selectedIndex + step + count) % count
    }

    func dismiss() {
        dismissedStart = suggestions?.start
        suggestions = nil
    }

    /// Pick this person, or the selected one. Returns what to write from the `@` on, and where it is.
    func pick(_ person: MentionCandidate?) -> (start: Int, tag: String)? {
        guard let suggestions else { return nil }
        let person = person ?? suggestions.people[selectedIndex]
        picked.append(MentionItem(id: person.id, name: person.name))
        return (Int(suggestions.start), Self.tag(for: person.name))
    }

    private static func tag(for name: String) -> String { "@\(name) " }
}
