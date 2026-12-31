import Observation
import XatCore

/// The channels, and the user's account in each one.
@MainActor
@Observable
final class AccountsModel {
    enum Screen: Equatable {
        /// It is not known yet whether there are accounts.
        case starting
        case choosing
        case linking(AccountItem)
        case chats
    }

    private(set) var all: [AccountItem] = []
    private let core: any CoreProtocol

    init(core: any CoreProtocol) {
        self.core = core
    }

    /// Returns whether one has just connected.
    func refresh() -> Bool {
        let connected = all.filter { $0.status == .connected }.map(\.channel)
        let fresh = core.accounts()
        if fresh != all { all = fresh }
        return all.contains { $0.status == .connected && !connected.contains($0.channel) }
    }

    /// What the window shows: the chats as soon as there is an account.
    var screen: Screen {
        if !linked.isEmpty { return .chats }
        if let linking { return .linking(linking) }
        return all.contains { $0.status == .starting } ? .starting : .choosing
    }

    var linked: [AccountItem] { all.filter(\.isLinked) }

    /// The one that is being linked, if there is one.
    var linking: AccountItem? { all.first(where: \.isLinking) }

    /// One more is being linked, so the window goes on showing the chats of the others.
    var isLinkingAnother: Bool { !linked.isEmpty && linking != nil }

    /// Whether the user has no account in this channel, or not any more.
    func isUnlinked(_ channel: String) -> Bool {
        all.contains { $0.channel == channel && !$0.isLinked && $0.status != .starting }
    }

    /// There is no account: it is not linked yet, or not any more.
    var isWaitingToLink: Bool {
        switch screen {
        case .choosing, .linking: true
        case .starting, .chats: false
        }
    }

    /// Start logging in, or start again after it was too late.
    func link(_ account: AccountItem) {
        core.link(channel: account.channel)
    }

    /// What the user wrote in each field of the form, in the same order.
    func submitLogin(_ account: AccountItem, answers: [String]) {
        core.submitLogin(channel: account.channel, answers: answers)
    }

    func cancelLinking(_ account: AccountItem) {
        core.cancelLinking(channel: account.channel)
    }

    func logOut(_ account: AccountItem) {
        core.logOut(channel: account.channel)
    }
}
