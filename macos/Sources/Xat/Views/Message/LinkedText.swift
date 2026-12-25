import AppKit
import SwiftUI
import XatCore

/// The text of a message, with its web links to click.
@MainActor
enum LinkedText {
    private static let detector = try? NSDataDetector(types: NSTextCheckingResult.CheckingType.link.rawValue)
    private static let cache = NSCache<NSString, NSAttributedString>()

    /// The people it mentions stand out.
    static func text(_ source: String, mentions: [MentionItem], color: Color) -> AttributedString {
        var text = withLinks(source)
        for mention in mentions {
            for found in source.ranges(of: "@\(mention.name)") {
                guard let range = text.range(of: found) else { continue }
                text[range].inlinePresentationIntent = .stronglyEmphasized
                text[range].foregroundColor = color
            }
        }
        return text
    }

    static func firstURL(in source: String) -> URL? { links(in: source).first?.url }

    private static func withLinks(_ source: String) -> AttributedString {
        if let known = cache.object(forKey: source as NSString) { return AttributedString(known) }
        var text = AttributedString(source)
        for link in links(in: source) {
            guard let found = Range(link.range, in: source), let range = text.range(of: found) else { continue }
            text[range].link = link.url
            text[range].underlineStyle = .single
        }
        cache.setObject(NSAttributedString(text), forKey: source as NSString)
        return text
    }

    /// Web links only: skip `mailto:` and phone numbers the detector also reports as links.
    private static func links(in source: String) -> [NSTextCheckingResult] {
        guard let detector, source.contains(".") else { return [] }
        let found = detector.matches(in: source, range: NSRange(source.startIndex..., in: source))
        return found.filter { ["http", "https"].contains($0.url?.scheme?.lowercased()) }
    }
}

extension AttributedString {
    /// The same range as in the string it was made from.
    fileprivate func range(of range: Range<String.Index>) -> Range<AttributedString.Index>? {
        guard let start = AttributedString.Index(range.lowerBound, within: self),
            let end = AttributedString.Index(range.upperBound, within: self)
        else { return nil }
        return start..<end
    }
}
