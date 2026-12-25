import SwiftUI
import XatCore

/// The photo or video of a message, with what it answers above.
struct VisualMessage: View {
    let message: MessageItem
    let media: MediaItem

    var body: some View {
        BubbleStack(spacing: 3, isTrailing: message.fromMe) {
            if let quote = message.quote {
                QuoteBlock(quote: quote, style: BubbleStyle(isOutgoing: message.fromMe))
                    .padding(5)
                    .background { BubbleBackground(fromMe: message.fromMe, hasTail: false) }
                    .fillsBubbleWidth()
            }
            MediaView(message: message, media: media)
                .overlay(alignment: metaAlignment) {
                    // With a caption, the time goes in its bubble.
                    if !message.hasBubble { MessageMeta(message: message).overPhoto() }
                }
        }
    }

    /// At the top while a video is sent: in a narrow one, "Sending…" would cover the duration.
    private var metaAlignment: Alignment {
        message.sending && media.kind.isVideo ? .topTrailing : .bottomTrailing
    }
}
