import SwiftUI
import XatCore

struct MediaView: View {
    @Environment(AppModel.self) private var model
    let message: MessageItem
    let media: MediaItem

    private var onBlue: Bool { message.fromMe }

    var body: some View {
        switch media.kind {
        case .image, .sticker:
            visual(showPlay: false)
                .onAppear { model.seen(message) }
                .onTapGesture { model.openFile(message) }
        case .video, .gif:
            visual(showPlay: true)
                .onTapGesture { model.openFile(message) }
        case .voice, .audio:
            AudioRow(message: message, media: media, onBlue: onBlue)
        case .document:
            HStack(spacing: 10) {
                Image(systemName: "doc.fill").font(.system(size: 26))
                    .foregroundStyle(onBlue ? AnyShapeStyle(.white) : AnyShapeStyle(accent))
                VStack(alignment: .leading) {
                    Text(media.fileName ?? "Document").lineLimit(1)
                    Text(media.askingPhone ? "Asking your phone…" : sizeLabel(media.size)).font(.caption).opacity(0.7)
                }
                .foregroundStyle(onBlue ? .white : .primary)
                Spacer(minLength: 12)
                if media.downloading {
                    ProgressView().controlSize(.small)
                } else {
                    Button {
                        model.openFile(message)
                    } label: {
                        Image(
                            systemName: media.localPath == nil
                                ? "arrow.down.circle.fill" : "arrow.up.forward.circle.fill"
                        )
                        .font(.title2)
                        .foregroundStyle(onBlue ? AnyShapeStyle(.white) : AnyShapeStyle(accent))
                    }
                    .buttonStyle(.plain)
                    .help(media.localPath == nil ? "Download" : "Open")
                }
            }
        }
    }

    /// The size when there is room for it; in a narrow conversation the media shrinks and keeps its shape.
    private var size: CGSize {
        if media.kind == .sticker { return CGSize(width: 150, height: 150) }
        let w = CGFloat(max(media.width, 1))
        let h = CGFloat(max(media.height, 1))
        if media.width == 0 || media.height == 0 { return CGSize(width: 300, height: 220) }
        let scale = min(320 / w, 320 / h, 1)
        return CGSize(width: max(w * scale, 120), height: max(h * scale, 80))
    }

    @ViewBuilder private func visual(showPlay: Bool) -> some View {
        let path =
            (media.kind == .image || media.kind == .sticker) ? (media.localPath ?? media.thumbPath) : media.thumbPath
        // Only the clear color sets the size: a photo that fills its frame would make it bigger.
        Color.clear
            .aspectRatio(size, contentMode: .fit)
            .frame(idealWidth: size.width, maxWidth: size.width)
            .overlay {
                ZStack {
                    if let path, let image = ImageCache.shared.image(path) {
                        Image(nsImage: image).resizable().scaledToFill()
                    } else {
                        Rectangle().fill(.quaternary)
                    }
                    if media.downloading {
                        VStack(spacing: 8) {
                            ProgressView().controlSize(.large)
                                .padding(10).glassEffect(.regular, in: .circle)
                            if media.askingPhone {
                                Text("Asking your phone…").font(.caption)
                                    .padding(.horizontal, 8).padding(.vertical, 3)
                                    .glassEffect(.regular, in: .capsule)
                            }
                        }
                    } else if showPlay {
                        Image(systemName: media.localPath == nil ? "arrow.down" : "play.fill")
                            .font(.title2).foregroundStyle(.white)
                            .frame(width: 52, height: 52)
                            .glassEffect(.regular.interactive(), in: .circle)
                    } else if media.failed {
                        Label("Tap to retry", systemImage: "exclamationmark.triangle").padding(8).glassEffect()
                    }
                }
            }
            .clipShape(.rect(cornerRadius: media.kind == .sticker ? 0 : 18, style: .continuous))
            .overlay(alignment: .bottomLeading) {
                if showPlay {
                    Text(duration(media.seconds)).font(.caption.monospacedDigit()).foregroundStyle(.white)
                        .padding(.horizontal, 8).padding(.vertical, 3)
                        .glassEffect(.regular, in: .capsule).padding(8)
                }
            }
            .contentShape(.rect)
    }
}
