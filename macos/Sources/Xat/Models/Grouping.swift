import XatCore

/// Where a message sits inside a run of consecutive messages from the same sender.
struct Grouping {
    var timestamp: Bool
    var first: Bool
    var last: Bool
}

private let groupGap: Int64 = 30 * 60

func grouping(_ msgs: [MessageItem], _ i: Int) -> Grouping {
    let m = msgs[i]
    func breaks(_ a: MessageItem, _ b: MessageItem) -> Bool { b.ts - a.ts > groupGap || !sameDay(a.ts, b.ts) }
    func sameSender(_ a: MessageItem, _ b: MessageItem) -> Bool {
        a.fromMe == b.fromMe && a.senderName == b.senderName && !a.deleted && !b.deleted
    }
    let prev = i > 0 ? msgs[i - 1] : nil
    let next = i + 1 < msgs.count ? msgs[i + 1] : nil
    let timestamp = prev.map { breaks($0, m) } ?? true
    let first = timestamp || prev.map { !sameSender($0, m) } ?? true
    let last = next.map { breaks(m, $0) || !sameSender(m, $0) } ?? true
    return Grouping(timestamp: timestamp, first: first, last: last)
}
