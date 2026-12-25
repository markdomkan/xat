import SwiftUI
import XatCore

/// The quoted message shown at the top of a reply; click it to jump to the original.
struct QuoteBlock: View {
    @Environment(AppModel.self) private var model
    let quote: QuoteItem
    let style: BubbleStyle

    private var tint: Color {
        if style.isOutgoing { return .white }
        return quote.fromMe ? .brand : Color(rgb: quote.senderColor)
    }

    var body: some View {
        Button {
            model.conversation.jump(to: quote.id)
        } label: {
            label
        }
        .buttonStyle(.plain)
        .help(t(.showOriginal))
        .accessibilityLabel("\(t(.replyToQuote, quote.senderName)): \(quote.text)")
    }

    private var label: some View {
        HStack(spacing: 8) {
            RoundedRectangle(cornerRadius: 2).fill(tint).frame(width: 3)
            VStack(alignment: .leading, spacing: 2) {
                Text(quote.senderName)
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(tint)
                    .lineLimit(1)
                Text(quote.text)
                    .font(.caption)
                    .foregroundStyle(style.secondary)
                    .lineLimit(2)
                    .multilineTextAlignment(.leading)
            }
            .padding(.vertical, 5)
            Spacer(minLength: 0)
            Thumbnail(path: quote.thumbPath, size: 40)
        }
        .padding(.trailing, quote.thumbPath == nil ? 10 : 4)
        .padding(.vertical, quote.thumbPath == nil ? 0 : 4)
        .frame(minWidth: 120, alignment: .leading)
        .fixedSize(horizontal: false, vertical: true)
        .background(style.card)
        .clipShape(.rect(cornerRadius: 10, style: .continuous))
        .contentShape(Rectangle())
    }
}
