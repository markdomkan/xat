import AppKit
import SwiftUI
import XatCore

/// Preview card of a link (title, description, thumbnail) like WhatsApp and Messages show.
/// Wide thumbnails go on top as a banner; square ones sit small on the left.
struct LinkCard: View {
    let link: LinkItem
    let style: BubbleStyle

    /// A wider card would only cut more of its banner.
    private static let widest: CGFloat = 468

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
        VStack(alignment: .leading, spacing: 0) {
            if link.thumbWide { banner }
            HStack(alignment: .top, spacing: 10) {
                if !link.thumbWide { Thumbnail(path: link.thumbPath, size: 56) }
                texts
                Spacer(minLength: 0)
            }
            .padding(8)
        }
        .frame(idealWidth: 300, maxWidth: Self.widest, alignment: .leading)
        .fixedSize(horizontal: false, vertical: true)
        .background(style.card)
        .clipShape(.rect(cornerRadius: 10, style: .continuous))
        .contentShape(Rectangle())
    }

    @ViewBuilder private var banner: some View {
        if let image = link.thumbPath.flatMap({ ImageCache.shared.image($0) }) {
            Color.clear
                .frame(height: 150)
                .overlay { Image(nsImage: image).resizable().scaledToFill() }
                .clipped()
        }
    }

    private var texts: some View {
        VStack(alignment: .leading, spacing: 2) {
            if !link.title.isEmpty {
                Text(link.title)
                    .font(.callout.weight(.semibold))
                    .foregroundStyle(style.text)
                    .lineLimit(2)
            }
            if !link.description.isEmpty {
                Text(link.description)
                    .font(.caption)
                    .foregroundStyle(style.secondary)
                    .lineLimit(2)
            }
            Text(link.domain)
                .font(.caption2)
                .foregroundStyle(style.secondary)
                .lineLimit(1)
        }
        .multilineTextAlignment(.leading)
    }
}
