import CoreGraphics
import Observation

/// Two-finger swipe right on a message to reply to it, like Messages and WhatsApp on iPhone.
@MainActor
@Observable
final class SwipeModel {
    enum Phase { case began, changed, ended, cancelled, other }
    enum Outcome: Equatable {
        /// Not a swipe on a message: the scroll view gets the event.
        case ignored
        case taken
        /// Taken, and it has just crossed the point where letting go replies.
        case crossedThreshold
        case reply(String)
    }

    /// Points past which letting go replies.
    static let threshold: CGFloat = 60

    /// Message under the pointer, the one a swipe acts on.
    var hovered: String?
    /// Message being swiped and how far.
    private(set) var id: String?
    private(set) var offset: CGFloat = 0

    private var candidate: String?
    private var travel = CGSize.zero
    private var decided = false

    func handle(_ phase: Phase, dx: CGFloat = 0, dy: CGFloat = 0, canReply: (String) -> Bool) -> Outcome {
        switch phase {
        case .began:
            candidate = hovered
            travel = .zero
            decided = false
            return .ignored
        case .changed:
            return decided ? move(dx) : decide(dx, dy, canReply)
        case .ended, .cancelled:
            guard let id else { return .ignored }
            let replies = phase == .ended && offset >= Self.threshold
            self.id = nil
            offset = 0
            return replies ? .reply(id) : .taken
        case .other:
            return id == nil ? .ignored : .taken
        }
    }

    /// Wait for a few points of travel to tell a swipe from a scroll.
    private func decide(_ dx: CGFloat, _ dy: CGFloat, _ canReply: (String) -> Bool) -> Outcome {
        travel.width += dx
        travel.height += dy
        guard abs(travel.width) + abs(travel.height) > 6 else { return .ignored }
        decided = true
        guard travel.width > abs(travel.height) * 1.5, let candidate, canReply(candidate) else { return .ignored }
        id = candidate
        offset = travel.width
        return .taken
    }

    private func move(_ dx: CGFloat) -> Outcome {
        guard id != nil else { return .ignored }
        let before = offset
        // Rubber band past the threshold.
        let step = offset > Self.threshold ? dx * 0.3 : dx
        offset = min(max(0, offset + step), Self.threshold + 30)
        return (before < Self.threshold) != (offset < Self.threshold) ? .crossedThreshold : .taken
    }
}
