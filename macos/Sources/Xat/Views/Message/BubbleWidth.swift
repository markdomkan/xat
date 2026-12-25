import SwiftUI

/// Limits a bubble to a share of the room its row has, and never to less than `atLeast` when that fits. It takes the
/// whole limit and keeps a narrower bubble at its side.
struct BubbleWidth: Layout {
    var atLeast: CGFloat = 480
    var share: CGFloat = 0.8
    var isTrailing = false

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let limit = limit(in: proposal.width)
        let offered = ProposedViewSize(width: limit ?? atLeast, height: proposal.height)
        let size = subviews.first?.sizeThatFits(offered) ?? .zero
        return CGSize(width: max(size.width, limit ?? 0), height: size.height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        subviews.first?.place(
            at: CGPoint(x: isTrailing ? bounds.maxX : bounds.minX, y: bounds.minY),
            anchor: isTrailing ? .topTrailing : .topLeading,
            proposal: ProposedViewSize(width: bounds.width, height: bounds.height))
    }

    private func limit(in available: CGFloat?) -> CGFloat? {
        guard let available else { return nil }
        guard available.isFinite else { return atLeast }
        return min(available, max(atLeast, available * share))
    }
}
