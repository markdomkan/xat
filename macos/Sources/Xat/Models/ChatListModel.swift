import Observation
import XatCore

/// The list of chats, and the search that filters it.
@MainActor
@Observable
final class ChatListModel {
    private static let highestBadge = 99

    private(set) var chats: [ChatItem] = []
    var search = "" { didSet { refresh() } }

    private let core: any CoreProtocol

    init(core: any CoreProtocol) {
        self.core = core
    }

    func refresh() {
        let fresh = core.chats(query: search)
        if fresh != chats { chats = fresh }
    }

    /// Nothing of the last account stays for the next one.
    func startOver() {
        if !search.isEmpty { search = "" }
    }

    func hasUnread(in chat: String) -> Bool {
        chats.contains { $0.id == chat && $0.unread > 0 }
    }

    /// Unread total for the Dock icon, like Messages.
    var badge: String {
        let unread = chats.reduce(0) { $0 + Int($1.unread) }
        if unread == 0 { return "" }
        return unread > Self.highestBadge ? "\(Self.highestBadge)+" : String(unread)
    }
}
