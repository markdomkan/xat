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
    @State private var language = LanguageModel()

    init() {
        // Before anything shows a text. macOS has already chosen among the languages of Info.plist,
        // with the one of the settings first.
        setLanguage(locale: Bundle.main.preferredLocalizations.first ?? "en")
        let notifier = SystemNotifier.make()
        let model = AppModel.live(notifier: notifier) { NSWorkspace.shared.open($0) }
        notifier?.open = { chat in
            model.selected = chat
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
                    Button(t(.checkForUpdates)) { updater.checkForUpdates(nil) }
                }
            }
            // Same commands WhatsApp (Chat menu) and Messages (Edit menu) offer.
            CommandMenu(t(.chatMenu)) {
                Button(t(.replyToLast)) { model.conversation.replyToLast() }
                    .keyboardShortcut("r", modifiers: .command)
                    .disabled(model.selected == nil)
            }
        }

        Settings {
            SettingsView(language: language)
                .environment(model)
                .tint(.brand)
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
        !Self.showMainWindow()
    }

    /// Bring the main window to the front, even if it was closed. Returns false if there is none yet.
    @MainActor @discardableResult
    static func showMainWindow() -> Bool {
        // Not the Settings window: SwiftUI names each window after its scene.
        let isMain = { (window: NSWindow) in window.identifier?.rawValue.hasPrefix("main") == true }
        guard let window = NSApp.windows.first(where: isMain) else { return false }
        NSApp.activate()
        window.makeKeyAndOrderFront(nil)
        return true
    }
}
