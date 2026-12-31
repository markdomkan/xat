import SwiftUI
import XatCore

struct ChatRow: View {
    let chat: ChatItem
    let isSelected: Bool

    var body: some View {
        HStack(alignment: .center, spacing: 8) {
            Circle()
                .fill(isSelected ? .white : .brand)
                .opacity(chat.unread > 0 ? 1 : 0)
                .frame(width: 9, height: 9)
            Avatar(id: chat.id, name: chat.name, path: chat.avatarPath, size: 40, isGroup: chat.isGroup)
                .overlay(alignment: .bottomTrailing) {
                    if let mark = chat.mark { ChannelDot(mark: mark) }
                }
            VStack(alignment: .leading, spacing: 1) {
                HStack(alignment: .firstTextBaseline) {
                    Text(chat.name).font(.body.weight(.semibold)).lineLimit(1)
                    Spacer(minLength: 4)
                    Text(lastActive)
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

    /// Nothing for a chat without messages.
    private var lastActive: String { chat.lastTs > 0 ? Date(unix: chat.lastTs).shortTime : "" }
}

/// The colour of the channel of a chat, on its picture.
private struct ChannelDot: View {
    let mark: ChannelMark

    var body: some View {
        Circle()
            .fill(Color(rgb: mark.color))
            .stroke(.background, lineWidth: 2)
            .frame(width: 13, height: 13)
            .help(mark.name)
            .accessibilityLabel(mark.name)
    }
}
