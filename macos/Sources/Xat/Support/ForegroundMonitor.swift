import AppKit

/// Says when the user has Xat in front: it is the active app and its window can be seen. Closing or
/// minimizing the window leaves the app active, and locking the screen only hides the window.
@MainActor
final class ForegroundMonitor: NSObject {
    private var isForeground = false
    private let onChange: (Bool) -> Void

    init(onChange: @escaping (Bool) -> Void) {
        self.onChange = onChange
        super.init()
        let changes = [
            NSApplication.didBecomeActiveNotification,
            NSApplication.didResignActiveNotification,
            NSWindow.didChangeOcclusionStateNotification,
        ]
        for name in changes {
            NotificationCenter.default.addObserver(self, selector: #selector(update), name: name, object: nil)
        }
    }

    @objc private func update() {
        let hasVisibleWindow = NSApp.windows.contains { $0.canBecomeMain && $0.occlusionState.contains(.visible) }
        let now = NSApp.isActive && hasVisibleWindow
        guard now != isForeground else { return }
        isForeground = now
        onChange(now)
    }
}
