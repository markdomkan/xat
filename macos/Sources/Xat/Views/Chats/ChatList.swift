import SwiftUI
import XatCore

struct ChatList: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        @Bindable var model = model
        List(selection: $model.selected) {
            if model.chatList.isNamingSomeone && model.chatList.search.isEmpty {
                Text(t(.newChatHint)).font(.callout).foregroundStyle(.secondary)
            }
            ForEach(model.chatList.chats, id: \.id) { chat in
                ChatRow(chat: chat, isSelected: model.selected == chat.id).tag(chat.id)
            }
            ForEach(model.chatList.newChats, id: \.id) { chat in
                Button {
                    model.start(chat)
                } label: {
                    NewChatRow(chat: chat)
                }
                .buttonStyle(.plain)
            }
        }
        .listStyle(.sidebar)
        .safeAreaInset(edge: .top) { StatusBanner() }
        .toolbar {
            if model.chatList.canStartChats {
                Button(t(.newChat), systemImage: "square.and.pencil", action: model.chatList.nameSomeone)
                    .help(t(.newChat))
            }
            SettingsLink { Label(t(.settings), systemImage: "gearshape") }
                .help(t(.settingsHint))
        }
    }
}

/// The same columns as `ChatRow`, so the titles line up.
private struct NewChatRow: View {
    let chat: NewChat

    var body: some View {
        HStack(spacing: 8) {
            // Where a chat has its unread dot.
            Color.clear.frame(width: 9, height: 9)
            Image(systemName: "square.and.pencil")
                .font(.title2)
                .foregroundStyle(.brand)
                .frame(width: 40, height: 40)
            VStack(alignment: .leading, spacing: 1) {
                Text(chat.title).font(.body.weight(.semibold)).lineLimit(1)
                Text(chat.channelName).font(.subheadline).foregroundStyle(.secondary)
            }
        }
        .padding(.vertical, 5)
        .frame(maxWidth: .infinity, alignment: .leading)
        .contentShape(.rect)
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
        case .starting, .unlinked, .linking, .connected, .unlinking:
            EmptyView()
        }
    }
}
