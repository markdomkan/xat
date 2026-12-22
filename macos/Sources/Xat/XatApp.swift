import AppKit
import CoreImage.CIFilterBuiltins
import Sparkle
import SwiftUI

@main
struct XatApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) var delegate
    @State private var model = AppModel()
    private let updater = Updates.controller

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

/// Sparkle checks GitHub Releases, downloads new versions and installs them.
enum Updates {
    /// nil when the app has no update key, as in `swift run`: Sparkle cannot check signatures there.
    @MainActor static let controller: SPUStandardUpdaterController? =
        (Bundle.main.object(forInfoDictionaryKey: "SUPublicEDKey") as? String).map { _ in
            SPUStandardUpdaterController(startingUpdater: true, updaterDelegate: nil, userDriverDelegate: nil)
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

struct RootView: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        Group {
            switch model.status {
            case .starting:
                ProgressView("Starting…").frame(maxWidth: .infinity, maxHeight: .infinity)
            case .qr(let code):
                PairingView(code: code)
            case .loggedOut:
                ContentUnavailableView("This device was logged out", systemImage: "iphone.slash",
                                       description: Text("Preparing a new code to link it again…"))
            default:
                MainView()
            }
        }
        .overlay(alignment: .bottom) {
            if let toast = model.toast {
                Text(toast)
                    .padding(.horizontal, 16).padding(.vertical, 10)
                    .glassEffect(.regular, in: .capsule)
                    .padding(.bottom, 90)
                    .transition(.move(edge: .bottom).combined(with: .opacity))
            }
        }
        .animation(.snappy, value: model.toast)
    }
}

struct PairingView: View {
    let code: String

    var body: some View {
        HStack(spacing: 48) {
            VStack(alignment: .leading, spacing: 14) {
                Text("Link Xat to your phone").font(.largeTitle.bold())
                Label("Open WhatsApp on your phone", systemImage: "1.circle")
                Label("Go to Settings → Linked devices → Link a device", systemImage: "2.circle")
                Label("Scan this code", systemImage: "3.circle")
            }
            .font(.title3)
            if let image = qrImage(code) {
                Image(nsImage: image)
                    .interpolation(.none)
                    .resizable()
                    .frame(width: 280, height: 280)
                    .padding(16)
                    .background(.white, in: .rect(cornerRadius: 20))
            }
        }
        .padding(40)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private func qrImage(_ text: String) -> NSImage? {
        let filter = CIFilter.qrCodeGenerator()
        filter.message = Data(text.utf8)
        filter.correctionLevel = "M"
        guard let output = filter.outputImage else { return nil }
        let rep = NSCIImageRep(ciImage: output.transformed(by: .init(scaleX: 10, y: 10)))
        let image = NSImage(size: rep.size)
        image.addRepresentation(rep)
        return image
    }
}
