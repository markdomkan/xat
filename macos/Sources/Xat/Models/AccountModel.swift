import Observation
import XatCore

/// The account and its connection. The app shows only one account for now.
@MainActor
@Observable
final class AccountModel {
    private(set) var status = CoreStatus.starting
    private var channel = ""
    private let core: any CoreProtocol

    init(core: any CoreProtocol) {
        self.core = core
    }

    /// Returns whether it has just connected.
    func refresh() -> Bool {
        let wasConnected = status == .connected
        if let account = core.accounts().first {
            channel = account.channel
            status = account.status
        }
        // There is only one channel to choose.
        if case .unlinked = status { core.link(channel: channel) }
        return status == .connected && !wasConnected
    }

    /// There is no account: it is not linked yet, or not any more.
    var isWaitingToLink: Bool {
        switch status {
        case .unlinked, .linking, .qr, .unlinking: true
        case .starting, .qrExpired, .syncing, .connected, .disconnected: false
        }
    }

    /// New pairing codes, after the last ones expired.
    func requestNewCode() {
        core.link(channel: channel)
    }

    /// There is an account to log out of.
    var canLogOut: Bool {
        switch status {
        case .syncing, .connected, .disconnected: true
        case .starting, .unlinked, .linking, .qr, .qrExpired, .unlinking: false
        }
    }

    /// What logging out does, to confirm it. Offline, the phone can't be told.
    var logOutWarning: String {
        guard case .disconnected = status else { return t(.logOutWarning) }
        return t(.logOutWarning) + " " + t(.logOutOffline)
    }

    func logOut() {
        core.logOut(channel: channel)
    }
}
