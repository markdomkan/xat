import AppKit
import SwiftUI

struct RootView: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        content
            .overlay(alignment: .bottom) {
                if let toast = model.toast.text {
                    Text(toast)
                        .padding(.horizontal, 16).padding(.vertical, 10)
                        .glassEffect(.regular, in: .capsule)
                        .padding(.bottom, 90)
                        .transition(.move(edge: .bottom).combined(with: .opacity))
                }
            }
            .animation(.snappy, value: model.toast.text)
            .onChange(of: model.chatList.badge, initial: true) { _, badge in NSApp.dockTile.badgeLabel = badge }
    }

    @ViewBuilder private var content: some View {
        switch model.accounts.screen {
        case .starting:
            ProgressView(t(.starting)).frame(maxWidth: .infinity, maxHeight: .infinity)
        case .choosing:
            ChannelChooser()
        case .linking(let account):
            PairingView(account: account)
        case .chats:
            MainView()
        }
    }
}
