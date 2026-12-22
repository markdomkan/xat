import AppKit
import Sparkle
import SwiftUI

@main
struct XatApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) var delegate
    @State private var model: AppModel
    private let foreground: ForegroundMonitor
    private let updater = Updates.controller

    init() {
        let model = AppModel.live { NSWorkspace.shared.open($0) }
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
        if !flag, let window = sender.windows.first(where: { $0.canBecomeMain }) {
            window.makeKeyAndOrderFront(nil)
            return false
        }
        return true
    }
}
