import SwiftUI
import XatCore

/// The media of a message, whichever kind it is.
struct MediaView: View {
    @Environment(AppModel.self) private var model
    let message: MessageItem
    let media: MediaItem

    var body: some View {
        let style = BubbleStyle(isOutgoing: message.fromMe)
        switch media.kind {
        case .image, .sticker:
            PictureView(media: media)
                .onAppear { model.files.seen(message) }
                .onTapGesture { model.files.open(message) }
        case .video, .gif:
            PictureView(media: media)
                .onTapGesture { model.files.open(message) }
        case .voice, .audio:
            AudioRow(message: message, media: media, style: style)
        case .document:
            DocumentRow(media: media, style: style) { model.files.open(message) }
        }
    }
}

struct DocumentRow: View {
    let media: MediaItem
    let style: BubbleStyle
    let open: () -> Void

    /// Its button would otherwise go to the far end of a wide conversation.
    private static let widest: CGFloat = 456

    private var isDownloaded: Bool { media.localPath != nil }

    var body: some View {
        HStack(spacing: 10) {
            Image(systemName: "doc.fill").font(.system(size: 26)).foregroundStyle(style.highlight)
            VStack(alignment: .leading) {
                Text(media.fileName ?? t(.document)).lineLimit(1)
                Text(media.reuploading ? t(.askingPhone) : .size(bytes: media.size)).font(.caption).opacity(0.7)
            }
            .foregroundStyle(style.text)
            Spacer(minLength: 12)
            if media.downloading {
                ProgressView().controlSize(.small)
            } else {
                Button(action: open) {
                    Image(systemName: isDownloaded ? "arrow.up.forward.circle.fill" : "arrow.down.circle.fill")
                        .font(.title2)
                        .foregroundStyle(style.highlight)
                }
                .buttonStyle(.plain)
                .help(isDownloaded ? t(.open) : t(.download))
            }
        }
        .frame(maxWidth: Self.widest)
    }
}
