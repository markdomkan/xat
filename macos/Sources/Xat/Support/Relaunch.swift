import AppKit

enum Relaunch {
    /// Quit, and open Xat again once this process is gone: two at once would share the chats.
    @MainActor
    static func now() {
        let waitAndOpen = "while kill -0 \"$1\" 2>/dev/null; do sleep 0.2; done; open \"$2\""
        let shell = Process()
        shell.executableURL = URL(filePath: "/bin/sh")
        shell.arguments = [
            "-c", waitAndOpen, "sh", String(ProcessInfo.processInfo.processIdentifier), Bundle.main.bundlePath,
        ]
        guard (try? shell.run()) != nil else { return }
        NSApp.terminate(nil)
    }
}
