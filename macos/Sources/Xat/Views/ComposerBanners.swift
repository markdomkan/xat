import AppKit
import SwiftUI
import XatCore

/// Preview of the link being typed, as it will be sent; ✕ sends the link as plain text.
struct DraftLinkBanner: View {
    @Environment(AppModel.self) private var model
    let draft: DraftLink

    var body: some View {
        HStack(spacing: 10) {
            if let p = draft.preview {
                if let path = p.thumbPath, let img = ImageCache.shared.image(path) {
                    Image(nsImage: img).resizable().scaledToFill()
                        .frame(width: 44, height: 44)
                        .clipShape(RoundedRectangle(cornerRadius: 6))
                }
                VStack(alignment: .leading, spacing: 1) {
                    Text(p.title.isEmpty ? p.domain : p.title).font(.callout.weight(.semibold)).lineLimit(1)
                    if !p.description.isEmpty {
                        Text(p.description).font(.caption).foregroundStyle(.secondary).lineLimit(1)
                    }
                    Text(p.domain).font(.caption2).foregroundStyle(.secondary).lineLimit(1)
                }
            } else {
                ProgressView().controlSize(.small)
                Text("Loading preview…").font(.callout).foregroundStyle(.secondary)
            }
            Spacer(minLength: 0)
            Button("Remove preview", systemImage: "xmark.circle.fill") { model.composer.dismissLink() }
                .labelStyle(.iconOnly).buttonStyle(.plain).foregroundStyle(.secondary)
                .help("Send the link without a preview")
        }
        .padding(.horizontal, 12).padding(.vertical, 8)
        .glassEffect(.regular, in: .rect(cornerRadius: 16, style: .continuous))
    }
}

/// "Replying to …" above the composer: who and what is being answered, with a way out.
struct ReplyBanner: View {
    @Environment(AppModel.self) private var model
    let message: MessageItem

    private var title: String { message.fromMe ? "You" : (message.senderName ?? model.header?.name ?? "") }
    private var tint: Color {
        message.fromMe ? accent : Color(rgb: message.senderColor)
    }
    private var thumb: NSImage? {
        guard let media = message.media else { return nil }
        let isPicture = media.kind == .image || media.kind == .sticker
        let path = media.thumbPath ?? (isPicture ? media.localPath : nil)
        return path.flatMap { ImageCache.shared.image($0) }
    }

    var body: some View {
        HStack(spacing: 10) {
            RoundedRectangle(cornerRadius: 2).fill(tint).frame(width: 3, height: 32)
            VStack(alignment: .leading, spacing: 1) {
                Text("Replying to \(title)").font(.caption.weight(.semibold)).foregroundStyle(tint)
                Text(message.summary).font(.callout).foregroundStyle(.secondary).lineLimit(1)
            }
            Spacer(minLength: 0)
            if let thumb {
                Image(nsImage: thumb).resizable().scaledToFill()
                    .frame(width: 34, height: 34)
                    .clipShape(RoundedRectangle(cornerRadius: 6))
            }
            Button("Cancel reply", systemImage: "xmark.circle.fill") { model.composer.cancelReply() }
                .labelStyle(.iconOnly).buttonStyle(.plain).foregroundStyle(.secondary)
                // Esc closes the list of people first.
                .keyboardShortcut(
                    model.composer.suggestions == nil ? KeyboardShortcut(.escape, modifiers: []) : nil
                )
                .help("Cancel reply (Esc)")
        }
        .padding(.horizontal, 12).padding(.vertical, 8)
        .glassEffect(.regular, in: .rect(cornerRadius: 16, style: .continuous))
        .contentShape(Rectangle())
        .onTapGesture { model.jump(to: message.id) }
    }
}

/// The people of the group that fit the `@` being typed.
struct MentionList: View {
    @Environment(AppModel.self) private var model
    let suggestions: MentionSuggestions

    private let rowHeight: CGFloat = 36
    /// More people scroll.
    private let visibleRows = 5

    var body: some View {
        let selected = model.composer.selectedSuggestion
        ScrollViewReader { proxy in
            ScrollView {
                LazyVStack(spacing: 0) {
                    ForEach(Array(suggestions.people.enumerated()), id: \.element.jid) { index, person in
                        row(person, selected: index == selected)
                    }
                }
            }
            .onChange(of: selected) { _, index in proxy.scrollTo(suggestions.people[index].jid) }
        }
        .frame(height: rowHeight * CGFloat(min(suggestions.people.count, visibleRows)))
        .padding(6)
        .glassEffect(.regular, in: .rect(cornerRadius: 16, style: .continuous))
    }

    private func row(_ person: MentionCandidate, selected: Bool) -> some View {
        Button {
            model.composer.mention(person)
        } label: {
            HStack(spacing: 8) {
                Avatar(jid: person.avatarJid, name: person.name, path: person.avatarPath, size: 26)
                Text(person.name).lineLimit(1)
                Spacer(minLength: 8)
                Text(person.number).font(.caption).foregroundStyle(.secondary).lineLimit(1)
            }
            .padding(.horizontal, 8)
            .frame(height: rowHeight)
            .background {
                if selected { RoundedRectangle(cornerRadius: 10).fill(accent.opacity(0.22)) }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .id(person.jid)
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}
