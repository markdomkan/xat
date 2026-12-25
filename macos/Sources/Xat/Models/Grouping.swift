import Foundation
import XatCore

/// Where a message sits inside a run of consecutive messages from the same sender.
struct Grouping: Equatable {
    /// A pause longer than this starts another run.
    private static let longestPause: Int64 = 30 * 60

    /// The first message of a day, which goes under a label with the day.
    let startsDay: Bool
    let isFirst: Bool
    let isLast: Bool
}

extension Grouping {
    init(of index: Int, in messages: [MessageItem]) {
        let message = messages[index]
        let previous = index > 0 ? messages[index - 1] : nil
        let next = index + 1 < messages.count ? messages[index + 1] : nil
        startsDay = previous.map { !$0.date.isSameDay(as: message.date) } ?? true
        isFirst = previous.map { !Self.goTogether($0, message) } ?? true
        isLast = next.map { !Self.goTogether(message, $0) } ?? true
    }

    private static func goTogether(_ message: MessageItem, _ next: MessageItem) -> Bool {
        next.ts - message.ts <= longestPause && message.date.isSameDay(as: next.date)
            && message.fromMe == next.fromMe && message.senderName == next.senderName
            && !message.deleted && !next.deleted
    }
}
