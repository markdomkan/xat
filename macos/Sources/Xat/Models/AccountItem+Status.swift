import XatCore

/// What the status of an account means for the window.
extension AccountItem {
    /// There is an account, connected or not.
    var isLinked: Bool {
        switch status {
        case .syncing, .connected, .disconnected: true
        case .starting, .unlinked, .linking, .qr, .qrExpired, .unlinking: false
        }
    }

    /// The user chose the channel, and still has to link the account.
    var isLinking: Bool {
        switch status {
        case .linking, .qr, .qrExpired: true
        case .starting, .unlinked, .syncing, .connected, .disconnected, .unlinking: false
        }
    }

    /// What logging out does, to confirm it. Offline, the phone can't be told.
    var logOutWarning: String {
        guard case .disconnected = status else { return t(.logOutWarning) }
        return t(.logOutWarning) + " " + t(.logOutOffline)
    }
}
