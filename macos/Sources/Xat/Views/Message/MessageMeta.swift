import SwiftUI
import XatCore

/// The time of a message, after "Edited" or "Sending…".
struct MessageMeta: View {
    let message: MessageItem

    private static let font = Font.caption2

    var body: some View {
        Text(Self.text(message)).font(Self.font).lineLimit(1).fixedSize()
    }

    /// With a dark background that keeps it readable over any photo.
    func overPhoto() -> some View {
        foregroundStyle(.white)
            .padding(.horizontal, 7)
            .padding(.vertical, 3)
            .background(.black.opacity(0.55), in: .capsule)
            .padding(8)
            .allowsHitTesting(false)
    }

    static func text(_ message: MessageItem) -> String {
        let time = message.date.clock
        if message.sending { return "\(t(.sending)) · \(time)" }
        return message.edited ? "\(t(.edited)) · \(time)" : time
    }

    /// Invisible copy to put after the text of the message, so that its last line leaves room for the time.
    static func room(for message: MessageItem) -> AttributedString {
        // Only the first space can break the line.
        var room = AttributedString("\u{2003}" + text(message).replacingOccurrences(of: " ", with: "\u{A0}"))
        room.font = font
        room.foregroundColor = .clear
        return room
    }
}
