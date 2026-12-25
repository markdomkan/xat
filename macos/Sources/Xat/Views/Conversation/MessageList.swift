import SwiftUI
import XatCore

/// The messages of the open chat, from the oldest to the newest.
struct MessageList: View {
    @Environment(AppModel.self) private var model
    @Binding var deleting: MessageItem?

    private var conversation: ConversationModel { model.conversation }

    var body: some View {
        ScrollViewReader { proxy in
            ScrollView {
                LazyVStack(spacing: 0) {
                    ForEach(Array(conversation.messages.enumerated()), id: \.element.id) { index, message in
                        row(message, at: index)
                    }
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 12)
            }
            .defaultScrollAnchor(.bottom)
            .onChange(of: conversation.messages.last?.id) { _, id in
                if let id { withAnimation(.snappy) { proxy.scrollTo(id, anchor: .bottom) } }
            }
            .onChange(of: model.selected) { _, _ in
                if let id = conversation.messages.last?.id { proxy.scrollTo(id, anchor: .bottom) }
            }
            .onChange(of: conversation.jumpTarget) { _, id in
                guard let id else { return }
                withAnimation(.snappy) { proxy.scrollTo(id, anchor: .center) }
                conversation.jumped()
            }
        }
    }

    @ViewBuilder private func row(_ message: MessageItem, at index: Int) -> some View {
        let grouping = Grouping(of: index, in: conversation.messages)
        if grouping.startsDay {
            Text(message.date.dayLabel)
                .font(.caption.weight(.semibold))
                .foregroundStyle(.secondary)
                .frame(maxWidth: .infinity)
                .padding(.top, index == 0 ? 4 : 14)
                .padding(.bottom, 6)
        }
        MessageRow(message: message, isGroup: conversation.isGroup, grouping: grouping, deleting: $deleting)
            .padding(.top, grouping.isFirst && !grouping.startsDay ? 8 : 2)
            .id(message.id)
    }
}
