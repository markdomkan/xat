import XatCore

/// What the status of an account means for the window.
extension AccountItem {
    /// There is an account, connected or not.
    var isLinked: Bool {
        switch status {
        case .syncing, .connected, .disconnected: true
        case .starting, .unlinked, .linking, .unlinking: false
        }
    }

    /// The user chose the channel, and still has to link the account.
    var isLinking: Bool { loginStep != nil }

    /// What the user has to do now to log in, while they are linking the account.
    var loginStep: LoginStep? {
        if case .linking(let step) = status { step } else { nil }
    }
}
