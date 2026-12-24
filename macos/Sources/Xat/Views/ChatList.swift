import SwiftUI
import XatCore

struct ChatList: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        @Bindable var model = model
        List(model.chats, id: \.jid, selection: $model.selected) { chat in
            ChatRow(chat: chat, selected: model.selected == chat.jid).tag(chat.jid)
        }
        .listStyle(.sidebar)
        .safeAreaInset(edge: .top) { StatusBanner() }
        .toolbar {
            SettingsLink { Label(t(.settings), systemImage: "gearshape") }
                .help(t(.settingsHint))
        }
    }
}

struct StatusBanner: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        switch model.status {
        case .syncing:
            Label(t(.syncingChats), systemImage: "arrow.triangle.2.circlepath")
                .font(.callout).foregroundStyle(.secondary).padding(.vertical, 4)
        case .disconnected(let message):
            Label(message, systemImage: "wifi.exclamationmark")
                .font(.callout).foregroundStyle(.orange).padding(.vertical, 4)
        default:
            EmptyView()
        }
    }
}

struct ChatRow: View {
    let chat: ChatItem
    let selected: Bool

    var body: some View {
        HStack(alignment: .center, spacing: 8) {
            Circle()
                .fill(chat.unread > 0 ? (selected ? Color.white : accent) : .clear)
                .frame(width: 9, height: 9)
            Avatar(jid: chat.jid, name: chat.name, path: chat.avatarPath, size: 40, group: chat.isGroup)
            VStack(alignment: .leading, spacing: 1) {
                HStack(alignment: .firstTextBaseline) {
                    Text(chat.name).font(.body.weight(.semibold)).lineLimit(1)
                    Spacer(minLength: 4)
                    Text(shortTime(chat.lastTs))
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                }
                Text(chat.preview.isEmpty ? " " : chat.preview)
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                    .lineLimit(2, reservesSpace: true)
            }
        }
        .padding(.vertical, 5)
    }
}
