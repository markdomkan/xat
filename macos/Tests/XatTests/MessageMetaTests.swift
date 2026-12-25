import SwiftUI
import Testing

@testable import Xat
@testable import XatCore

@MainActor
struct MessageMetaTests {
    private let model = AppModel(core: FakeCore()) { _ in }

    @Test func theTimeGoesAfterTheStateOfTheMessage() {
        let time = Date(unix: 0).clock
        #expect(MessageMeta.text(message("m")) == time)
        #expect(MessageMeta.text(message("m") { $0.edited = true }) == "Edited · \(time)")
        #expect(MessageMeta.text(message("m") { $0.sending = true }) == "Sending… · \(time)")
    }

    @Test func theTimeOfAShortMessageGoesOnItsLine() {
        #expect(height("hi") < height("hi\nhi"))
        #expect(abs(height("hi\nhi") - 2 * height("hi") + bubbleMargins) <= 2)
    }

    @Test func theTimeGoesBelowTextWrittenFromRightToLeft() {
        #expect(height("שלום") > height("hi") + 5)
    }

    @Test(arguments: ["שלום", "hi مرحبا"])
    func hebrewAndArabicAreRightToLeft(text: String) {
        #expect(text.hasRightToLeft)
    }

    @Test(arguments: ["Hola, què tal? 👋", "你好", "Привет"])
    func otherScriptsAreNotRightToLeft(text: String) {
        #expect(!text.hasRightToLeft)
    }

    private let bubbleMargins: CGFloat = 14

    private func height(_ text: String) -> CGFloat {
        let row = MessageRow(
            message: message("m", text), isGroup: false,
            grouping: Grouping(startsDay: false, isFirst: true, isLast: true),
            deleting: .constant(nil))
        return NSHostingController(rootView: row.environment(model))
            .sizeThatFits(in: CGSize(width: 600, height: 10_000)).height
    }
}
