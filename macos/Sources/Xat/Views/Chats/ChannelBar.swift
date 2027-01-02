import SwiftUI
import XatCore

/// Beside the chats: all of them, or only the ones of a channel.
struct ChannelBar: View {
    static let width: CGFloat = 72

    @Environment(AppModel.self) private var model

    var body: some View {
        ScrollView {
            VStack(spacing: 6) {
                ForEach(model.chatList.filters, id: \.channel) { ChannelFilterButton(filter: $0) }
            }
            .padding(.vertical, 8)
        }
        .scrollIndicators(.never)
        .frame(width: Self.width)
    }
}

private struct ChannelFilterButton: View {
    let filter: ChannelFilter
    @Environment(AppModel.self) private var model

    var body: some View {
        Button {
            model.chatList.channel = filter.channel
        } label: {
            VStack(spacing: 4) {
                icon.overlay(alignment: .topTrailing) { UnreadBadge(count: filter.unreadChats).offset(x: 8, y: -5) }
                Text(filter.name).font(.caption2).lineLimit(1)
            }
            .frame(width: ChannelBar.width - 12)
            .padding(.vertical, 7)
            .background(isChosen ? AnyShapeStyle(.quaternary) : AnyShapeStyle(.clear), in: .rect(cornerRadius: 10))
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .help(filter.name)
        .accessibilityAddTraits(isChosen ? .isSelected : [])
    }

    private var isChosen: Bool { model.chatList.channel == filter.channel }

    @ViewBuilder private var icon: some View {
        if let color = filter.color {
            ChannelIcon(name: filter.name, color: color, size: 32)
        } else {
            Image(systemName: "tray.2.fill").font(.title3).foregroundStyle(.secondary).frame(width: 32, height: 32)
        }
    }
}

private struct UnreadBadge: View {
    let count: UInt32

    var body: some View {
        if count > 0 {
            Text(ChatListModel.badge(count))
                .font(.caption2.weight(.semibold))
                .monospacedDigit()
                .foregroundStyle(.white)
                .padding(.horizontal, 5)
                .frame(minWidth: 16, minHeight: 16)
                .background(.red, in: .capsule)
        }
    }
}
