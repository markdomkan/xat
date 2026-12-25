import Foundation
import XatCore

// What the views show of dates, durations and sizes, in the language of the system.

extension Date {
    private static let clockFormatter = formatter(date: .none, time: .short)
    private static let shortDateFormatter = formatter(date: .short, time: .none)

    private static func formatter(date: DateFormatter.Style, time: DateFormatter.Style) -> DateFormatter {
        let formatter = DateFormatter()
        formatter.dateStyle = date
        formatter.timeStyle = time
        return formatter
    }

    /// `seconds` is a Unix time.
    init(unix seconds: Int64) {
        self.init(timeIntervalSince1970: TimeInterval(seconds))
    }

    /// The hour and the minutes.
    var clock: String { Self.clockFormatter.string(from: self) }

    /// When a chat was last active: the time of today, or the day.
    var shortTime: String {
        if Calendar.current.isDateInToday(self) { return clock }
        return recentDay ?? Self.shortDateFormatter.string(from: self)
    }

    /// The day, above its first message.
    var dayLabel: String {
        if Calendar.current.isDateInToday(self) { return t(.today) }
        return recentDay ?? formatted(date: .abbreviated, time: .omitted)
    }

    func isSameDay(as other: Date) -> Bool { Calendar.current.isDate(self, inSameDayAs: other) }

    /// "Yesterday" or the day of the week; `nil` for a day that is more than a week ago.
    private var recentDay: String? {
        let calendar = Calendar.current
        if calendar.isDateInYesterday(self) { return t(.yesterday) }
        let (day, today) = (calendar.startOfDay(for: self), calendar.startOfDay(for: .now))
        guard let days = calendar.dateComponents([.day], from: day, to: today).day, days < 7 else { return nil }
        return formatted(.dateTime.weekday(.wide))
    }
}

extension MessageItem {
    var date: Date { Date(unix: ts) }
}

extension String {
    /// Minutes and seconds.
    static func duration(seconds: UInt32) -> String {
        String(format: "%d:%02d", seconds / 60, seconds % 60)
    }

    /// Nothing for a size that is not known.
    static func size(bytes: UInt64) -> String {
        bytes == 0 ? "" : ByteCountFormatter.string(fromByteCount: Int64(bytes), countStyle: .file)
    }

    /// Whether it has Hebrew, Arabic or another script written from right to left.
    var hasRightToLeft: Bool {
        unicodeScalars.contains { scalar in
            switch scalar.value {
            case 0x590...0x8FF, 0xFB1D...0xFDFF, 0xFE70...0xFEFE, 0x10800...0x10FFF, 0x1E800...0x1EFFF: true
            default: false
            }
        }
    }
}
