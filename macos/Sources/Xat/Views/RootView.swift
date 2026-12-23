import AppKit
import SwiftUI

struct RootView: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        Group {
            switch model.status {
            case .starting:
                ProgressView("Starting…").frame(maxWidth: .infinity, maxHeight: .infinity)
            case .qr(let code, let expiresAt):
                PairingView(code: code, expiresAt: Date(timeIntervalSince1970: TimeInterval(expiresAt)))
            case .qrExpired:
                PairingView(code: nil, expiresAt: nil)
            case .loggedOut:
                ContentUnavailableView(
                    "This device was logged out", systemImage: "iphone.slash",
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
        .onChange(of: model.badge, initial: true) { _, badge in NSApp.dockTile.badgeLabel = badge }
    }
}
