import CoreGraphics
import Testing

@testable import Xat

@MainActor
struct SwipeModelTests {
    private let swipe = SwipeModel()

    /// Start a gesture over message "a" and move this much.
    private func start(dx: CGFloat, dy: CGFloat = 0, canReply: Bool = true) -> SwipeModel.Outcome {
        swipe.hovered = "a"
        _ = swipe.handle(.began) { _ in canReply }
        return swipe.handle(.changed, dx: dx, dy: dy) { _ in canReply }
    }

    private func move(_ dx: CGFloat) -> SwipeModel.Outcome {
        swipe.handle(.changed, dx: dx) { _ in true }
    }

    @Test func lettingGoPastTheThresholdReplies() {
        #expect(start(dx: 20) == .taken)
        #expect(move(30) == .taken)
        #expect(move(15) == .crossedThreshold)
        #expect(swipe.handle(.ended) { _ in true } == .reply("a"))
        #expect(swipe.id == nil && swipe.offset == 0)
    }

    @Test func lettingGoBeforeTheThresholdDoesNothing() {
        #expect(start(dx: 20) == .taken)
        #expect(swipe.handle(.ended) { _ in true } == .taken)
    }

    @Test func aCancelledSwipeDoesNotReply() {
        _ = start(dx: 80)
        #expect(swipe.handle(.cancelled) { _ in true } == .taken)
    }

    @Test func verticalAndLeftGesturesScroll() {
        #expect(start(dx: 8, dy: 10) == .ignored)
        #expect(move(50) == .ignored)
        #expect(start(dx: -20) == .ignored)
    }

    @Test func messagesThatCannotBeAnsweredDoNotMove() {
        #expect(start(dx: 20, canReply: false) == .ignored)
        #expect(swipe.id == nil)
    }

    @Test func theMessageStopsShortlyAfterTheThreshold() {
        _ = start(dx: 50)
        for _ in 0..<50 { _ = move(20) }
        #expect(swipe.offset == SwipeModel.threshold + 30)
    }
}
