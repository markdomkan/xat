import SwiftUI
import XatCore

/// "Replying to …" above the composer: who and what is being answered, with a way out.
struct ReplyBanner: View {
    @Environment(AppModel.self) private var model
    let message: MessageItem

    private var title: String {
        message.fromMe ? t(.you) : (message.senderName ?? model.conversation.header?.name ?? "")
    }
    private var tint: Color { message.fromMe ? .brand : Color(rgb: message.senderColor) }
    private var thumbnail: String? {
        guard let media = message.media else { return nil }
        let isPicture = media.kind == .image || media.kind == .sticker
        return media.thumbPath ?? (isPicture ? media.localPath : nil)
    }

    var body: some View {
        HStack(spacing: 10) {
            RoundedRectangle(cornerRadius: 2).fill(tint).frame(width: 3, height: 32)
            VStack(alignment: .leading, spacing: 1) {
                Text(t(.replyingTo, title)).font(.caption.weight(.semibold)).foregroundStyle(tint)
                Text(message.summary).font(.callout).foregroundStyle(.secondary).lineLimit(1)
            }
            Spacer(minLength: 0)
            Thumbnail(path: thumbnail, size: 34)
            DismissButton(title: t(.cancelReply)) { model.composer.cancelReply() }
                // Esc closes the list of people first.
                .keyboardShortcut(model.composer.mentions.suggestions == nil ? .cancelAction : nil)
                .help(t(.cancelReplyEsc))
        }
        .padding(.horizontal, 12).padding(.vertical, 8)
        .glassEffect(.regular, in: .rect(cornerRadius: 16, style: .continuous))
        .contentShape(Rectangle())
        .onTapGesture { model.conversation.jump(to: message.id) }
    }
}
