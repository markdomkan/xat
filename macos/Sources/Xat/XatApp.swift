import AppKit
import Sparkle
import SwiftUI
import XatCore

@main
struct XatApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) var delegate
    @State private var model: AppModel
    private let foreground: ForegroundMonitor
    private let updater = Updates.controller

    init() {
        // Before anything shows a text. macOS has already chosen among the languages of Info.plist.
        setLanguage(locale: Bundle.main.preferredLocalizations.first ?? "en")
        let notifier = SystemNotifier.make()
        let model = AppModel.live(notifier: notifier) { NSWorkspace.shared.open($0) }
        notifier?.open = { jid in
            model.selected = jid
            AppDelegate.showMainWindow()
        }
        _model = State(initialValue: model)
        foreground = ForegroundMonitor { model.setForeground($0) }
    }

    var body: some Scene {
        // A single main window: closing it keeps Xat running (connected, receiving
        // messages); clicking the Dock icon brings it back.
        Window("Xat", id: "main") {
            RootView()
                .environment(model)
                .frame(minWidth: 760, minHeight: 480)
        }
        .defaultSize(width: 1100, height: 720)
        .commands {
            CommandGroup(after: .appInfo) {
                if let updater {
                    Button("Check for Updates…") { updater.checkForUpdates(nil) }
                }
            }
            // Same commands WhatsApp (Chat menu) and Messages (Edit menu) offer.
            CommandMenu("Chat") {
                Button("Reply to Last Message") { model.replyToLast() }
                    .keyboardShortcut("r", modifiers: .command)
                    .disabled(model.selected == nil)
            }
        }
    }
}

final class AppDelegate: NSObject, NSApplicationDelegate {
    func applicationDidFinishLaunching(_ notification: Notification) {
        // Launched as a bare executable (swift run) the app would otherwise stay in the background.
        NSApp.setActivationPolicy(.regular)
        NSApp.activate()
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { false }

    /// Dock click with no window showing: bring the main window back.
    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
        flag || !Self.showMainWindow()
    }

    /// Bring the main window to the front, even if it was closed. Returns false if there is none yet.
    @MainActor @discardableResult
    static func showMainWindow() -> Bool {
        guard let window = NSApp.windows.first(where: { $0.canBecomeMain || $0.isMiniaturized }) else { return false }
        NSApp.activate()
        window.makeKeyAndOrderFront(nil)
        return true
    }
}
