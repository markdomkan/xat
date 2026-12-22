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
        #expect(groups.map(\.timestamp) == [true, false, false])
    }

    @Test func aLongPauseShowsTheTimeAgain() {
        let list = [message("a", ts: 1000), message("b", ts: 1000 + 31 * 60)]
        let second = grouping(list, 1)
        #expect(second.timestamp && second.first)
    }
}
