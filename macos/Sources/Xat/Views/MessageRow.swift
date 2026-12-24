import AppKit
import SwiftUI
import XatCore

struct MessageRow: View {
    @Environment(AppModel.self) private var model
    let message: MessageItem
    let isGroup: Bool
    let grouping: Grouping
    @Binding var deleting: MessageItem?
    @State private var hovering = false
    /// The emojis to react with are open.
    @State private var picking = false

    private var fromMe: Bool { message.fromMe }
    private var media: MediaItem? { message.deleted ? nil : message.media }
    private var isVisual: Bool {
        guard let k = media?.kind else { return false }
        return k == .image || k == .sticker || k == .video || k == .gif
    }
    private var hasBubble: Bool {
        !message.text.isEmpty || media?.kind == .voice || media?.kind == .audio || media?.kind == .document
    }
    private var showAvatar: Bool { isGroup && !fromMe }
    /// How far this message is being swiped to reply.
    private var swipe: CGFloat { model.swipe.id == message.id ? model.swipe.offset : 0 }

    var body: some View {
        if message.deleted {
            Text(
                (fromMe
                    ? t(.youDeletedAMessage) : t(.someoneDeletedAMessage, message.senderName ?? t(.someone)))
                    + " · \(clock(message.ts))"
            )
            .font(.caption).foregroundStyle(.secondary)
            .frame(maxWidth: .infinity)
            .padding(.vertical, 4)
            .contextMenu { menu }
        } else {
            HStack(alignment: .bottom, spacing: 6) {
                if fromMe { Spacer(minLength: 90) }
                if showAvatar {
                    Group {
                        if grouping.last, let name = message.senderName {
                            Avatar(
                                jid: message.senderJid ?? name, name: name, path: message.senderAvatarPath,
                                size: 28, fetch: message.senderJid != nil)
                        } else {
                            Color.clear
                        }
                    }
                    .frame(width: 28, height: 28)
                }
                VStack(alignment: fromMe ? .trailing : .leading, spacing: 2) {
                    if isGroup, !fromMe, grouping.first, let name = message.senderName {
                        Text(name).font(.caption.weight(.semibold))
                            .foregroundStyle(Color(rgb: message.senderColor))
                            .padding(.leading, 12)
                    }
                    if let media, isVisual {
                        BubbleStack(spacing: 3, trailing: fromMe) {
                            if let quote = message.quote {
                                QuoteBlock(quote: quote, inOutgoing: fromMe)
                                    .padding(5)
                                    .background { BubbleBackground(fromMe: fromMe, tail: false) }
                                    .fillsBubbleWidth()
                            }
                            MediaView(message: message, media: media)
                                .overlay(alignment: photoMetaAlignment) {
                                    if !hasBubble { MessageMeta(message: message).overPhoto() }
                                }
                        }
                        .overlay(alignment: fromMe ? .leading : .trailing) {
                            if !hasBubble { reactButton }
                        }
                    }
                    if hasBubble {
                        bubble
                    }
                    if !message.reactions.isEmpty {
                        ReactionsBadge(message: message)
                            .padding(.horizontal, 10)
                            .padding(.top, -8)
                    }
                }
                .contextMenu { menu }
                .offset(x: swipe)
                .background(alignment: .leading) {
                    // Revealed behind the bubble as it slides right.
                    Image(systemName: "arrowshape.turn.up.left.circle.fill")
                        .font(.system(size: 22))
                        .symbolRenderingMode(.palette)
                        .foregroundStyle(.white, swipe >= SwipeModel.threshold ? accent : Color.secondary.opacity(0.6))
                        .opacity(min(1, swipe / SwipeModel.threshold))
                        .scaleEffect(
                            swipe >= SwipeModel.threshold ? 1.1 : 0.6 + 0.4 * min(1, swipe / SwipeModel.threshold)
                        )
                        .animation(.snappy(duration: 0.15), value: swipe >= SwipeModel.threshold)
                        .padding(.leading, 4)
                }
                if !fromMe { Spacer(minLength: 90) }
            }
            .contentShape(Rectangle())
            .onHover { inside in
                hovering = inside
                if inside {
                    model.swipe.hovered = message.id
                } else if model.swipe.hovered == message.id {
                    model.swipe.hovered = nil
                }
            }
            .background {
                if model.highlighted == message.id {
                    RoundedRectangle(cornerRadius: 10).fill(accent.opacity(0.22)).padding(-4)
                        .transition(.opacity)
                } else if model.composer.replyingTo?.id == message.id {
                    RoundedRectangle(cornerRadius: 10).fill(accent.opacity(0.1)).padding(-4)
                        .transition(.opacity)
                }
            }
            .animation(.easeOut(duration: 0.2), value: model.composer.replyingTo?.id == message.id)
            .animation(.easeOut(duration: 0.4), value: model.highlighted == message.id)
        }
    }

    private var bubble: some View {
        BubbleStack(spacing: 6) {
            if let quote = message.quote, !isVisual {
                QuoteBlock(quote: quote, inOutgoing: fromMe)
                    .padding(.horizontal, -6)
                    .padding(.top, -1)
                    .fillsBubbleWidth()
            }
            if let media, !isVisual {
                MediaView(message: message, media: media)
            }
            if let link = message.link, media == nil {
                LinkCard(link: link, inOutgoing: fromMe)
                    .padding(.horizontal, -6)
                    .padding(.top, message.quote == nil ? -1 : 0)
                    .fillsBubbleWidth()
            }
            if !message.text.isEmpty {
                Text(bubbleText + (metaFitsInText ? MessageMeta.room(for: message) : ""))
                    .foregroundStyle(fromMe ? .white : .primary)
                    .tint(fromMe ? .white : accent)
            }
            if !metaFitsInText {
                MessageMeta(message: message).hidden().padding(.top, -4)
            }
        }
        // In the corner of the bubble, over the room left for it above.
        .overlay(alignment: .bottomTrailing) {
            MessageMeta(message: message)
                .foregroundStyle(fromMe ? Color.white.opacity(0.8) : Color.primary.opacity(0.7))
                // Already read with the text.
                .accessibilityHidden(metaFitsInText)
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 7)
        .background {
            BubbleBackground(fromMe: fromMe, tail: grouping.last)
        }
        // Before the frame, which is wider than the bubble when the text is short.
        .overlay(alignment: fromMe ? .leading : .trailing) { reactButton }
        .frame(maxWidth: 480, alignment: fromMe ? .trailing : .leading)
        .fixedSize(horizontal: false, vertical: true)
    }

    private var bubbleText: AttributedString {
        Linkified.text(message.text, mentions: message.mentions, color: fromMe ? .white : accent)
    }

    /// At the top while a video is sent: in a narrow one, "Sending…" would cover the duration.
    private var photoMetaAlignment: Alignment {
        message.sending && (media?.kind == .video || media?.kind == .gif) ? .topTrailing : .bottomTrailing
    }

    /// The time goes at the end of the last line. A right-to-left line ends on the other side, so there it goes below.
    private var metaFitsInText: Bool { !message.text.isEmpty && !hasRightToLeft(message.text) }

    /// Just outside the edge of the bubble that faces the middle.
    @ViewBuilder private var reactButton: some View {
        if message.canReact, hovering || picking {
            ReactButton(message: message, picking: $picking).offset(x: fromMe ? -32 : 32)
        }
    }

    @ViewBuilder private var menu: some View {
        if message.canReply {
            Button(t(.reply), systemImage: "arrowshape.turn.up.left") { model.composer.startReply(message) }
        }
        if message.canReact {
            Button(t(.reactEllipsis), systemImage: "face.smiling") { picking = true }
        }
        if !message.deleted, let label = message.media?.transcribe {
            Button(label, systemImage: "text.quote") { model.transcribe(message) }
        }
        if !message.deleted, let text = message.text.isEmpty ? message.media?.transcript : message.text {
            Button(t(.copy), systemImage: "doc.on.doc") {
                NSPasteboard.general.clearContents()
                NSPasteboard.general.setString(text, forType: .string)
            }
        }
        if !message.deleted, let url = message.link.flatMap({ URL(string: $0.url) }) ?? Linkified.firstURL(message.text)
        {
            Button(t(.openLink), systemImage: "safari") { NSWorkspace.shared.open(url) }
            Button(t(.copyLink), systemImage: "link") {
                NSPasteboard.general.clearContents()
                NSPasteboard.general.setString(url.absoluteString, forType: .string)
            }
        }
        if message.canEdit {
            Button(t(.edit), systemImage: "pencil") { model.composer.startEdit(message) }
        }
        Divider()
        Button(t(.delete), systemImage: "trash", role: .destructive) { deleting = message }
    }
}
