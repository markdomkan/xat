import AppKit
import SwiftUI
import XatCore

/// Preview card of a link (title, description, thumbnail) like WhatsApp and Messages show.
/// Wide thumbnails go on top as a banner; square ones sit small on the left.
struct LinkCard: View {
    let link: LinkItem
    /// Drawn inside a green outgoing bubble (white text) or a grey incoming one.
    let inOutgoing: Bool

    private var image: NSImage? { link.thumbPath.flatMap { ImageCache.shared.image($0) } }
    private var secondary: AnyShapeStyle { inOutgoing ? AnyShapeStyle(.white.opacity(0.8)) : AnyShapeStyle(.secondary) }

    var body: some View {
        Button {
            if let url = URL(string: link.url) { NSWorkspace.shared.open(url) }
        } label: {
            label
        }
        .buttonStyle(.plain)
        .help(link.url)
        .accessibilityLabel(t(.linkLabel, link.title.isEmpty ? link.domain : link.title))
    }

    private var label: some View {
        let img = image
        let wide = img != nil && link.thumbWide
        return VStack(alignment: .leading, spacing: 0) {
            if let img, wide {
                Color.clear
                    .frame(height: 150)
                    .overlay { Image(nsImage: img).resizable().scaledToFill() }
                    .clipped()
            }
            HStack(alignment: .top, spacing: 10) {
                if let img, !wide {
                    Image(nsImage: img).resizable().scaledToFill()
                        .frame(width: 56, height: 56)
                        .clipShape(RoundedRectangle(cornerRadius: 6))
                }
                VStack(alignment: .leading, spacing: 2) {
                    if !link.title.isEmpty {
                        Text(link.title)
                            .font(.callout.weight(.semibold))
                            .foregroundStyle(inOutgoing ? AnyShapeStyle(.white) : AnyShapeStyle(.primary))
                            .lineLimit(2)
                    }
                    if !link.description.isEmpty {
                        Text(link.description)
                            .font(.caption)
                            .foregroundStyle(secondary)
                            .lineLimit(2)
                    }
                    Text(link.domain)
                        .font(.caption2)
                        .foregroundStyle(secondary)
                        .lineLimit(1)
                }
                .multilineTextAlignment(.leading)
                Spacer(minLength: 0)
            }
            .padding(8)
        }
        .frame(idealWidth: 300, alignment: .leading)
        .fixedSize(horizontal: false, vertical: true)
        .background(
            RoundedRectangle(cornerRadius: 10, style: .continuous)
                .fill(inOutgoing ? AnyShapeStyle(.black.opacity(0.16)) : AnyShapeStyle(.primary.opacity(0.07)))
        )
        .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
        .contentShape(Rectangle())
    }
}

/// Message text with web links made clickable.
@MainActor
enum Linkified {
    private static let detector = try? NSDataDetector(types: NSTextCheckingResult.CheckingType.link.rawValue)
    private static let cache = NSCache<NSString, NSAttributedString>()

    static func text(_ s: String) -> AttributedString {
        if let hit = cache.object(forKey: s as NSString) { return AttributedString(hit) }
        var out = AttributedString(s)
        for match in matches(s) {
            guard let url = match.url, let r = Range(match.range, in: s),
                let lo = AttributedString.Index(r.lowerBound, within: out),
                let hi = AttributedString.Index(r.upperBound, within: out)
            else { continue }
            out[lo..<hi].link = url
            out[lo..<hi].underlineStyle = .single
        }
        cache.setObject(NSAttributedString(out), forKey: s as NSString)
        return out
    }

    /// The text of a bubble, with the people it mentions standing out.
    static func text(_ s: String, mentions: [MentionItem], color: Color) -> AttributedString {
        var out = text(s)
        for mention in mentions {
            let tag = "@\(mention.name)"
            var from = s.startIndex
            while let found = s.range(of: tag, range: from..<s.endIndex) {
                if let lo = AttributedString.Index(found.lowerBound, within: out),
                    let hi = AttributedString.Index(found.upperBound, within: out)
                {
                    out[lo..<hi].inlinePresentationIntent = .stronglyEmphasized
                    out[lo..<hi].foregroundColor = color
                }
                from = found.upperBound
            }
        }
        return out
    }

    static func firstURL(_ s: String) -> URL? { matches(s).first?.url }

    /// Web links only: skip `mailto:` and phone numbers the detector also reports as links.
    private static func matches(_ s: String) -> [NSTextCheckingResult] {
        guard let detector, s.contains(".") else { return [] }
        return detector.matches(in: s, range: NSRange(s.startIndex..., in: s)).filter {
            guard let scheme = $0.url?.scheme?.lowercased() else { return false }
            return scheme == "http" || scheme == "https"
        }
    }
}
