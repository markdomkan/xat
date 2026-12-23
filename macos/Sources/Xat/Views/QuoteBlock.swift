import SwiftUI
import XatCore

/// The quoted message shown at the top of a reply; click it to jump to the original.
struct QuoteBlock: View {
    @Environment(AppModel.self) private var model
    let quote: QuoteItem
    /// Drawn inside a green outgoing bubble (white text) or a grey incoming one.
    let inOutgoing: Bool

    private var tint: Color {
        if inOutgoing { return .white }
        return quote.fromMe ? accent : Color(rgb: quote.senderColor)
    }

    var body: some View {
        Button {
            model.jump(to: quote.id)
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
                    .foregroundStyle(inOutgoing ? AnyShapeStyle(.white.opacity(0.85)) : AnyShapeStyle(.secondary))
                    .lineLimit(2)
                    .multilineTextAlignment(.leading)
            }
            .padding(.vertical, 5)
            Spacer(minLength: 0)
            if let path = quote.thumbPath, let img = ImageCache.shared.image(path) {
                Image(nsImage: img).resizable().scaledToFill()
                    .frame(width: 40, height: 40)
                    .clipShape(RoundedRectangle(cornerRadius: 6))
            }
        }
        .padding(.trailing, quote.thumbPath == nil ? 10 : 4)
        .padding(.vertical, quote.thumbPath == nil ? 0 : 4)
        .padding(.leading, 0)
        .frame(minWidth: 120, alignment: .leading)
        .fixedSize(horizontal: false, vertical: true)
        .background(
            RoundedRectangle(cornerRadius: 10, style: .continuous)
                .fill(inOutgoing ? AnyShapeStyle(.black.opacity(0.16)) : AnyShapeStyle(.primary.opacity(0.07)))
        )
        .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
        .contentShape(Rectangle())
    }
}
