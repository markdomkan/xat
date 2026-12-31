import SwiftUI
import XatCore

struct ChatList: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        @Bindable var model = model
        List(model.chatList.chats, id: \.id, selection: $model.selected) { chat in
            ChatRow(chat: chat, isSelected: model.selected == chat.id).tag(chat.id)
        }
        .listStyle(.sidebar)
        .safeAreaInset(edge: .top) { StatusBanner() }
        .toolbar {
            SettingsLink { Label(t(.settings), systemImage: "gearshape") }
                .help(t(.settingsHint))
        }
    }
}

/// What the accounts that are not up to date are doing.
struct StatusBanner: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        VStack(spacing: 0) {
            ForEach(model.accounts.linked, id: \.channel) { StatusLine(account: $0) }
        }
    }
}

private struct StatusLine: View {
    let account: AccountItem

    var body: some View {
        switch account.status {
        case .syncing:
            Label(t(.syncingChats), systemImage: "arrow.triangle.2.circlepath")
                .font(.callout).foregroundStyle(.secondary).padding(.vertical, 4)
        case .disconnected(let message):
            Label(message, systemImage: "wifi.exclamationmark")
                .font(.callout).foregroundStyle(.orange).padding(.vertical, 4)
        case .starting, .unlinked, .linking, .qr, .qrExpired, .connected, .unlinking:
            EmptyView()
        }
    }
}
