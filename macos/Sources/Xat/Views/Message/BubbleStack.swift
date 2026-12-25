import SwiftUI

private struct FillsWidth: LayoutValueKey {
    static let defaultValue = false
}

extension View {
    /// Inside a `BubbleStack`: stretch to the stack's width without making it wider.
    func fillsBubbleWidth() -> some View { layoutValue(key: FillsWidth.self, value: true) }
}

/// Vertical stack as wide as its widest child, where children marked `fillsBubbleWidth()`
/// count only with their natural width and then stretch to fill.
struct BubbleStack: Layout {
    var spacing: CGFloat = 6
    /// Puts the children narrower than the stack at its right edge.
    var isTrailing = false

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let width = width(for: subviews, in: proposal)
        let heights = subviews.map { $0.sizeThatFits(ProposedViewSize(width: width, height: nil)).height }
        return CGSize(width: width, height: heights.reduce(0, +) + spacing * CGFloat(max(0, subviews.count - 1)))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var y = bounds.minY
        for subview in subviews {
            let height = subview.sizeThatFits(ProposedViewSize(width: bounds.width, height: nil)).height
            subview.place(
                at: CGPoint(x: isTrailing ? bounds.maxX : bounds.minX, y: y),
                anchor: isTrailing ? .topTrailing : .topLeading,
                proposal: ProposedViewSize(width: bounds.width, height: height))
            y += height + spacing
        }
    }

    private func width(for subviews: Subviews, in proposal: ProposedViewSize) -> CGFloat {
        let limit = proposal.width ?? .infinity
        return subviews.map { subview in
            let natural =
                subview[FillsWidth.self]
                ? ProposedViewSize.unspecified : ProposedViewSize(width: proposal.width, height: nil)
            return min(subview.sizeThatFits(natural).width, limit)
        }.max() ?? 0
    }
}
