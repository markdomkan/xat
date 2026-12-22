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
                .keyboardShortcut(.escape, modifiers: [])
                .help("Cancel reply (Esc)")
        }
        .padding(.horizontal, 12).padding(.vertical, 8)
        .glassEffect(.regular, in: .rect(cornerRadius: 16, style: .continuous))
        .contentShape(Rectangle())
        .onTapGesture { model.jump(to: message.id) }
    }
}
