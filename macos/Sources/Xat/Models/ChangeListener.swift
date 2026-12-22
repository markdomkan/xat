import Synchronization
import XatCore

/// Carries the core's "something changed" to the main actor, joining bursts into one refresh.
final class ChangeListener: CoreListener {
    private struct State {
        var pending = false
        var refresh: (@MainActor @Sendable () -> Void)?
    }

    private let state = Mutex(State())

    func connect(_ refresh: @escaping @MainActor @Sendable () -> Void) {
        state.withLock { $0.refresh = refresh }
    }

    /// Called by the core from its own threads.
    func onChange() {
        let isFirst = state.withLock { state in
            defer { state.pending = true }
            return !state.pending
        }
        guard isFirst else { return }
        Task { @MainActor in
            try? await Task.sleep(for: .milliseconds(30))
            let refresh = state.withLock { state in
                state.pending = false
                return state.refresh
            }
            refresh?()
        }
    }
}
