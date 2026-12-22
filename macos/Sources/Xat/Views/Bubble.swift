import SwiftUI

private struct FillsWidth: LayoutValueKey { static let defaultValue = false }

extension View {
    /// Inside a `BubbleStack`: stretch to the stack's width without making it wider.
    func fillsBubbleWidth() -> some View { layoutValue(key: FillsWidth.self, value: true) }
}

/// Vertical stack as wide as its widest child, where children marked `fillsBubbleWidth()`
/// count only with their natural width and then stretch to fill.
struct BubbleStack: Layout {
    var spacing: CGFloat = 6
    /// Puts the children narrower than the stack at its right edge.
    var trailing = false

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let w = width(proposal, subviews)
        let heights = subviews.map { $0.sizeThatFits(ProposedViewSize(width: w, height: nil)).height }
        return CGSize(width: w, height: heights.reduce(0, +) + spacing * CGFloat(max(0, subviews.count - 1)))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var y = bounds.minY
        for s in subviews {
            let h = s.sizeThatFits(ProposedViewSize(width: bounds.width, height: nil)).height
            s.place(
                at: CGPoint(x: trailing ? bounds.maxX : bounds.minX, y: y),
                anchor: trailing ? .topTrailing : .topLeading,
                proposal: ProposedViewSize(width: bounds.width, height: h))
            y += h + spacing
        }
    }

    private func width(_ proposal: ProposedViewSize, _ subviews: Subviews) -> CGFloat {
        let limit = proposal.width ?? .infinity
        return subviews.map { s in
            let natural =
                s[FillsWidth.self] ? ProposedViewSize.unspecified : ProposedViewSize(width: proposal.width, height: nil)
            return min(s.sizeThatFits(natural).width, limit)
        }.max() ?? 0
    }
}

/// Rounded bubble with the Messages tail on the last bubble of a group.
struct BubbleBackground: View {
    let fromMe: Bool
    let tail: Bool

    var body: some View {
        let fill = fromMe ? outgoingBubble : incomingBubble
        ZStack(alignment: fromMe ? .bottomTrailing : .bottomLeading) {
            RoundedRectangle(cornerRadius: 18, style: .continuous).fill(fill)
            if tail {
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
struct BubbleTail: Shape {
    func path(in r: CGRect) -> Path {
        let w = r.width
        let h = r.height
        var p = Path()
        p.move(to: CGPoint(x: 0, y: 0))
        p.addLine(to: CGPoint(x: w * 0.6, y: 0))
        p.addCurve(
            to: CGPoint(x: w, y: h),
            control1: CGPoint(x: w * 0.6, y: h * 0.62),
            control2: CGPoint(x: w * 0.78, y: h * 0.9))
        p.addCurve(
            to: CGPoint(x: w * 0.1, y: h * 0.84),
            control1: CGPoint(x: w * 0.62, y: h * 1.04),
            control2: CGPoint(x: w * 0.3, y: h))
        p.addLine(to: CGPoint(x: 0, y: h * 0.6))
        p.closeSubpath()
        return p
    }
}
