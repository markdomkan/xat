import SwiftUI
import XatCore

/// A message in the conversation, at the side of who wrote it.
struct MessageRow: View {
    @Environment(AppModel.self) private var model
    let message: MessageItem
    let isGroup: Bool
    let grouping: Grouping
    @Binding var deleting: MessageItem?
    @State private var isHovered = false
    /// The emojis to react with are open.
    @State private var isPicking = false

    /// The free side, at least this wide.
    private static let freeSide: CGFloat = 90

    private var showsSender: Bool { isGroup && !message.fromMe }

    var body: some View {
        if message.deleted {
            DeletedNotice(message: message).contextMenu { menu }
        } else {
            HStack(alignment: .bottom, spacing: 6) {
                if message.fromMe { Spacer(minLength: Self.freeSide) }
                if showsSender { senderAvatar }
                content
                if !message.fromMe { Spacer(minLength: Self.freeSide) }
            }
            .contentShape(Rectangle())
            .onHover(perform: hover)
            .background { highlight }
            .animation(.easeOut(duration: 0.2), value: isBeingAnswered)
            .animation(.easeOut(duration: 0.4), value: isHighlighted)
        }
    }

    private var content: some View {
        VStack(alignment: message.fromMe ? .trailing : .leading, spacing: 2) {
            if showsSender, grouping.isFirst, let name = message.senderName {
                Text(name).font(.caption.weight(.semibold))
                    .foregroundStyle(Color(rgb: message.senderColor))
                    .padding(.leading, 12)
            }
            if let media = message.visualMedia {
                VisualMessage(message: message, media: media)
                    .overlay(alignment: innerEdge) { if !message.hasBubble { reactButton } }
            }
            if message.hasBubble {
                BubbleWidth(isTrailing: message.fromMe) {
                    MessageBubble(message: message, hasTail: grouping.isLast)
                        // Inside the layout, which is wider than the bubble when the text is short.
                        .overlay(alignment: innerEdge) { reactButton }
                }
                .fixedSize(horizontal: false, vertical: true)
            }
            if !message.reactions.isEmpty {
                ReactionsBadge(message: message)
                    .padding(.horizontal, 10)
                    .padding(.top, -8)
            }
        }
        .contextMenu { menu }
        .slides(by: swipe)
        // Or the row would offer the message only half of its width, and the free side the other half.
        .layoutPriority(1)
    }

    private var menu: some View {
        MessageMenu(message: message, isPicking: $isPicking, deleting: $deleting)
    }

    /// Beside the last message of each run; the others leave its place empty.
    @ViewBuilder private var senderAvatar: some View {
        let size: CGFloat = 28
        if grouping.isLast, let name = message.senderName {
            Avatar(id: message.senderId, name: name, path: message.senderAvatarPath, size: size)
        } else {
            Color.clear.frame(width: size, height: size)
        }
    }

    // MARK: Reacting

    /// The side of the bubble that faces the middle.
    private var innerEdge: Alignment { message.fromMe ? .leading : .trailing }

    /// Just outside the inner edge.
    @ViewBuilder private var reactButton: some View {
        if message.canReact, isHovered || isPicking {
            ReactButton(message: message, isPicking: $isPicking).offset(x: message.fromMe ? -32 : 32)
        }
    }

    // MARK: Swiping

    /// How far this message is being swiped to reply.
    private var swipe: CGFloat {
        let swipe = model.conversation.swipe
        return swipe.id == message.id ? swipe.offset : 0
    }

    private func hover(_ isInside: Bool) {
        isHovered = isInside
        let swipe = model.conversation.swipe
        if isInside {
            swipe.hovered = message.id
        } else if swipe.hovered == message.id {
            swipe.hovered = nil
        }
    }

    // MARK: Highlighting

    private var isHighlighted: Bool { model.conversation.highlighted == message.id }
    private var isBeingAnswered: Bool { model.composer.replyingTo?.id == message.id }

    @ViewBuilder private var highlight: some View {
        if isHighlighted || isBeingAnswered {
            RoundedRectangle(cornerRadius: 10)
                .fill(.brand.opacity(isHighlighted ? 0.22 : 0.1))
                .padding(-4)
                .transition(.opacity)
        }
    }
}

/// In place of a message that was deleted.
private struct DeletedNotice: View {
    let message: MessageItem

    var body: some View {
        Text("\(notice) · \(message.date.clock)")
            .font(.caption).foregroundStyle(.secondary)
            .frame(maxWidth: .infinity)
            .padding(.vertical, 4)
    }

    private var notice: String {
        message.fromMe
            ? t(.youDeletedAMessage)
            : t(.someoneDeletedAMessage, message.senderName ?? t(.someone))
    }
}
