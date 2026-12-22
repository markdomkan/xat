import AppKit
import SwiftUI

// Messages layout with WhatsApp-style greens, so it never looks like Messages itself.
// Outgoing bubbles use a deep emerald (#0B6B4F) so white text stays readable;
// accents (badges, icons, send button) use a brighter green (#25B074) so they stand out.
let accent = Color(red: 0.145, green: 0.690, blue: 0.455)
// Keep outgoingBubble in sync with Assets.xcassets/AccentColor, which colors the selected chat.
let outgoingBubble = Color(red: 0.043, green: 0.420, blue: 0.310)
let incomingBubble = Color(
    nsColor: NSColor(name: nil) { appearance in
        appearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
            ? NSColor(srgbRed: 0.165, green: 0.173, blue: 0.184, alpha: 1)
            : NSColor(srgbRed: 0.831, green: 0.843, blue: 0.863, alpha: 1)
    })

extension Color {
    /// A colour from the core, as 0xRRGGBB.
    init(rgb: UInt32) {
        self.init(
            red: Double(rgb >> 16 & 0xFF) / 255, green: Double(rgb >> 8 & 0xFF) / 255, blue: Double(rgb & 0xFF) / 255)
    }
}
