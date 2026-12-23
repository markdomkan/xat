import Foundation

private let clockFormatter: DateFormatter = {
    let f = DateFormatter()
    f.timeStyle = .short
    f.dateStyle = .none
    return f
}()

private let shortDateFormatter: DateFormatter = {
    let f = DateFormatter()
    f.dateStyle = .short
    f.timeStyle = .none
    return f
}()

func date(_ ts: Int64) -> Date { Date(timeIntervalSince1970: TimeInterval(ts)) }

func clock(_ ts: Int64) -> String { clockFormatter.string(from: date(ts)) }

func shortTime(_ ts: Int64) -> String {
    guard ts > 0 else { return "" }
    let d = date(ts)
    let cal = Calendar.current
    if cal.isDateInToday(d) { return clockFormatter.string(from: d) }
    if cal.isDateInYesterday(d) { return t(.yesterday) }
    if let days = cal.dateComponents([.day], from: cal.startOfDay(for: d), to: cal.startOfDay(for: .now)).day, days < 7
    {
        return d.formatted(.dateTime.weekday(.wide))
    }
    return shortDateFormatter.string(from: d)
}

func sameDay(_ a: Int64, _ b: Int64) -> Bool { Calendar.current.isDate(date(a), inSameDayAs: date(b)) }

func duration(_ secs: UInt32) -> String { String(format: "%d:%02d", secs / 60, secs % 60) }

func sizeLabel(_ bytes: UInt64) -> String {
    bytes == 0 ? "" : ByteCountFormatter.string(fromByteCount: Int64(bytes), countStyle: .file)
}
