import SwiftUI
import XatCore

/// The text of a message, with the audio, document or link that goes with it.
struct MessageBubble: View {
    let message: MessageItem
    let hasTail: Bool

    private var style: BubbleStyle { BubbleStyle(isOutgoing: message.fromMe) }

    /// The time goes at the end of the last line. A right-to-left line ends on the other side, so there it goes below.
    private var fitsMetaInText: Bool { !message.text.isEmpty && !message.text.hasRightToLeft }

    var body: some View {
        BubbleStack(spacing: 6) {
            // A photo has the quote above it.
            if let quote = message.quote, message.visualMedia == nil {
                QuoteBlock(quote: quote, style: style)
                    .padding(.horizontal, -6)
                    .padding(.top, -1)
                    .fillsBubbleWidth()
            }
            if let media = message.bubbleMedia {
                MediaView(message: message, media: media)
            }
            if let link = message.link, message.media == nil {
                LinkCard(link: link, style: style)
                    .padding(.horizontal, -6)
                    .padding(.top, message.quote == nil ? -1 : 0)
                    .fillsBubbleWidth()
            }
            if !message.text.isEmpty {
                Text(text)
                    .foregroundStyle(style.text)
                    .tint(style.highlight)
            }
            if !fitsMetaInText {
                MessageMeta(message: message).hidden().padding(.top, -4)
            }
        }
        // In the corner of the bubble, over the room left for it above.
        .overlay(alignment: .bottomTrailing) {
            MessageMeta(message: message)
                .foregroundStyle(message.fromMe ? Color.white.opacity(0.8) : Color.primary.opacity(0.7))
                // Already read with the text.
                .accessibilityHidden(fitsMetaInText)
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 7)
        .background { BubbleBackground(fromMe: message.fromMe, hasTail: hasTail) }
    }

    private var text: AttributedString {
        let text = LinkedText.text(message.text, mentions: message.mentions, color: style.highlight)
        return fitsMetaInText ? text + MessageMeta.room(for: message) : text
    }
}
