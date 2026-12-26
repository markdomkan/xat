import SwiftUI
import Testing

@testable import Xat
@testable import XatCore

@MainActor
struct BubbleWidthTests {
    private let model = AppModel(core: FakeCore()) { _ in }
    private let long = String(repeating: "one word after another ", count: 40)

    private func height(_ text: String, fromMe: Bool, in width: CGFloat) -> CGFloat {
        let row = MessageRow(
            message: message("m", text) { $0.fromMe = fromMe }, isGroup: false,
            grouping: Grouping(startsDay: false, isFirst: true, isLast: true),
            deleting: .constant(nil))
        return NSHostingController(rootView: row.environment(model))
            .sizeThatFits(in: CGSize(width: width, height: 10_000)).height
    }

    @Test(arguments: [true, false])
    func aLongTextHasFewerLinesInAWideConversation(fromMe: Bool) {
        #expect(height(long, fromMe: fromMe, in: 1400) < height(long, fromMe: fromMe, in: 600) * 0.7)
    }

    /// 100 pt more than the old widest bubble, which half of the row could not give it.
    @Test func aBubbleIsNotHeldToHalfOfItsRow() {
        #expect(height(long, fromMe: false, in: 700) < height(long, fromMe: false, in: 500))
    }
}
