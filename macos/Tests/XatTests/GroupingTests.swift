import Foundation
import Testing

@testable import Xat
@testable import XatCore

struct GroupingTests {
    @Test func consecutiveMessagesOfOnePersonGoTogether() {
        let list = [
            sent(at: 1000, by: "Ana"), sent(at: 1010, by: "Ana"), sent(at: 1020, by: "Berta"),
        ]
        let groups = list.indices.map { Grouping(of: $0, in: list) }
        #expect(groups.map(\.isFirst) == [true, false, true])
        #expect(groups.map(\.isLast) == [false, true, true])
        #expect(groups.map(\.startsDay) == [true, false, false])
    }

    @Test func aLongPauseStartsAnotherGroupInTheSameDay() {
        let noon = midnight + 12 * 3600
        let list = [sent(at: noon), sent(at: noon + 31 * 60)]
        #expect(Grouping(of: 0, in: list).isLast)
        #expect(Grouping(of: 1, in: list).isFirst)
        #expect(!Grouping(of: 1, in: list).startsDay)
    }

    @Test func aNewDayShowsItsLabelEvenAfterAShortPause() {
        let list = [sent(at: midnight - 60), sent(at: midnight + 60)]
        let second = Grouping(of: 1, in: list)
        #expect(second.startsDay && second.isFirst)
    }

    private func sent(at ts: Int64, by sender: String? = nil) -> MessageItem {
        message("a") {
            $0.ts = ts
            $0.senderName = sender
        }
    }

    private let midnight = Int64(Calendar.current.startOfDay(for: .now).timeIntervalSince1970)
}
