import Observation
import XatCore

/// The list of chats, and the search and the channel that filter it.
@MainActor
@Observable
final class ChatListModel {
    private static let highestBadge = 99

    private(set) var chats: [ChatItem] = []
    /// The ones that can be started with whoever the search names.
    private(set) var newChats: [NewChat] = []
    private(set) var canStartChats = false
    /// The user asked for a new chat and is about to write in the search who it is with.
    var isNamingSomeone = false
    /// Empty when there is only one channel: there is nothing to choose.
    private(set) var filters: [ChannelFilter] = []
    /// Chats with something unread, for the Dock icon.
    private(set) var badge = ""
    var search = "" { didSet { refresh() } }
    /// `nil` for all of them.
    var channel: String? { didSet { if channel != oldValue { refresh() } } }

    private let core: any CoreProtocol

    init(core: any CoreProtocol) {
        self.core = core
    }

    func refresh() {
        let freshFilters = core.channelFilters()
        if freshFilters != filters { filters = freshFilters }
        // The account of that channel is gone. Setting it comes back here.
        if channel != nil, !filters.contains(where: { $0.channel == channel }) {
            channel = nil
            return
        }
        let fresh = core.chats(query: search, channel: channel)
        if fresh != chats { chats = fresh }
        let freshNewChats = core.newChats(query: search, channel: channel)
        if freshNewChats != newChats { newChats = freshNewChats }
        let canStart = core.canStartChats()
        if canStart != canStartChats { canStartChats = canStart }
        let freshBadge = Self.badge(core.unreadChats())
        if freshBadge != badge { badge = freshBadge }
    }

    /// In any channel: the chosen one may not have someone new.
    func nameSomeone() {
        channel = nil
        search = ""
        isNamingSomeone = true
    }

    /// Nothing of the last account stays for the next one.
    func startOver() {
        if !search.isEmpty { search = "" }
    }

    /// Empty if there is nothing unread.
    static func badge(_ unread: UInt32) -> String {
        if unread == 0 { return "" }
        return unread > highestBadge ? "\(highestBadge)+" : String(unread)
    }
}
