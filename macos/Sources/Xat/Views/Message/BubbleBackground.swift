import SwiftUI

/// Rounded bubble with the Messages tail on the last bubble of a group.
struct BubbleBackground: View {
    let fromMe: Bool
    let hasTail: Bool

    var body: some View {
        let fill = BubbleStyle(isOutgoing: fromMe).fill
        ZStack(alignment: fromMe ? .bottomTrailing : .bottomLeading) {
            RoundedRectangle(cornerRadius: 18, style: .continuous).fill(fill)
            if hasTail {
                BubbleTail()
                    .fill(fill)
                    .frame(width: 15, height: 17)
                    .scaleEffect(x: fromMe ? 1 : -1, y: 1)
                    .offset(x: fromMe ? 5 : -5)
            }
        }
    }
}

/// Tail drawn for an outgoing bubble (pointing right); mirrored for incoming ones.
/// The left part overlaps the bubble; the rest fills the rounded corner and curls out.
private struct BubbleTail: Shape {
    func path(in rect: CGRect) -> Path {
        let width = rect.width
        let height = rect.height
        var path = Path()
        path.move(to: CGPoint(x: 0, y: 0))
        path.addLine(to: CGPoint(x: width * 0.6, y: 0))
        path.addCurve(
            to: CGPoint(x: width, y: height),
            control1: CGPoint(x: width * 0.6, y: height * 0.62),
            control2: CGPoint(x: width * 0.78, y: height * 0.9))
        path.addCurve(
            to: CGPoint(x: width * 0.1, y: height * 0.84),
            control1: CGPoint(x: width * 0.62, y: height * 1.04),
            control2: CGPoint(x: width * 0.3, y: height))
        path.addLine(to: CGPoint(x: 0, y: height * 0.6))
        path.closeSubpath()
        return path
    }
}
