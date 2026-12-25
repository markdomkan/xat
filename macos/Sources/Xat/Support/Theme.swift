import AppKit
import SwiftUI

// Messages layout with WhatsApp-style greens, so it never looks like Messages itself.
// Outgoing bubbles use a deep emerald (#0B6B4F) so white text stays readable;
// accents (badges, icons, send button) use a brighter green (#25B074) so they stand out.
extension ShapeStyle where Self == Color {
    static var brand: Color { Color(red: 0.145, green: 0.690, blue: 0.455) }
    /// Keep it in sync with Assets.xcassets/AccentColor, which colors the selected chat.
    static var outgoingBubble: Color { Color(red: 0.043, green: 0.420, blue: 0.310) }
    static var incomingBubble: Color {
        Color(
            nsColor: NSColor(name: nil) { appearance in
                appearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
                    ? NSColor(srgbRed: 0.165, green: 0.173, blue: 0.184, alpha: 1)
                    : NSColor(srgbRed: 0.831, green: 0.843, blue: 0.863, alpha: 1)
            })
    }
}

extension Color {
    /// A colour from the core, as 0xRRGGBB.
    init(rgb: UInt32) {
        let part = { (shift: UInt32) in Double(rgb >> shift & 0xFF) / 255 }
        self.init(red: part(16), green: part(8), blue: part(0))
    }
}

/// The colours of what goes inside a bubble: white on the green of ours, the usual ones on grey.
struct BubbleStyle {
    let isOutgoing: Bool

    var fill: Color { isOutgoing ? .outgoingBubble : .incomingBubble }
    var text: Color { isOutgoing ? .white : .primary }
    /// Icons, links and mentions.
    var highlight: Color { isOutgoing ? .white : .brand }
    var secondary: AnyShapeStyle { isOutgoing ? AnyShapeStyle(.white.opacity(0.85)) : AnyShapeStyle(.secondary) }
    /// Behind a card inside the bubble.
    var card: Color { isOutgoing ? .black.opacity(0.16) : .primary.opacity(0.07) }
}
