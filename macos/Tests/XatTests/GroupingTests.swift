import Foundation
import Testing

@testable import Xat

struct GroupingTests {
    @Test func consecutiveMessagesOfOnePersonGoTogether() {
        let list = [
            message("a", ts: 1000, sender: "Ana"), message("b", ts: 1010, sender: "Ana"),
            message("c", ts: 1020, sender: "Berta"),
        ]
        let groups = list.indices.map { grouping(list, $0) }
        #expect(groups.map(\.first) == [true, false, true])
        #expect(groups.map(\.last) == [false, true, true])
        #expect(groups.map(\.newDay) == [true, false, false])
    }

    @Test func aLongPauseStartsAnotherGroupInTheSameDay() {
        let noon = midnight + 12 * 3600
        let list = [message("a", ts: noon), message("b", ts: noon + 31 * 60)]
        #expect(grouping(list, 0).last)
        #expect(grouping(list, 1).first)
        #expect(!grouping(list, 1).newDay)
    }

    @Test func aNewDayShowsItsLabelEvenAfterAShortPause() {
        let list = [message("a", ts: midnight - 60), message("b", ts: midnight + 60)]
        let second = grouping(list, 1)
        #expect(second.newDay && second.first)
    }

    private let midnight = Int64(Calendar.current.startOfDay(for: .now).timeIntervalSince1970)
}
