import SwiftUI
import XatCore

/// A photo, a sticker or the first frame of a video.
struct PictureView: View {
    let media: MediaItem

    var body: some View {
        // Only the clear color sets the size: a photo that fills its frame would make it bigger.
        Color.clear
            .aspectRatio(size, contentMode: .fit)
            .frame(idealWidth: size.width, maxWidth: size.width)
            .overlay {
                ZStack {
                    picture
                    state
                }
            }
            .clipShape(.rect(cornerRadius: media.kind == .sticker ? 0 : 18, style: .continuous))
            .overlay(alignment: .bottomLeading) {
                if media.kind.isVideo {
                    Text(String.duration(seconds: media.seconds))
                        .font(.caption.monospacedDigit()).foregroundStyle(.white)
                        .padding(.horizontal, 8).padding(.vertical, 3)
                        .glassEffect(.regular, in: .capsule).padding(8)
                }
            }
            .contentShape(.rect)
    }

    /// The size when there is room for it; in a narrow conversation the media shrinks and keeps its shape.
    private var size: CGSize {
        if media.kind == .sticker { return CGSize(width: 150, height: 150) }
        guard media.width > 0, media.height > 0 else { return CGSize(width: 300, height: 220) }
        let (width, height) = (CGFloat(media.width), CGFloat(media.height))
        let longestSide: CGFloat = 320
        let scale = min(longestSide / width, longestSide / height, 1)
        return CGSize(width: max(width * scale, 120), height: max(height * scale, 80))
    }

    @ViewBuilder private var picture: some View {
        // The file of a video is not a picture.
        let path = media.kind.isVideo ? media.thumbPath : media.localPath ?? media.thumbPath
        if let path, let image = ImageCache.shared.image(path) {
            Image(nsImage: image).resizable().scaledToFill()
        } else {
            Rectangle().fill(.quaternary)
        }
    }

    @ViewBuilder private var state: some View {
        if media.downloading {
            DownloadProgress(isReuploading: media.reuploading)
        } else if media.kind.isVideo {
            Image(systemName: media.localPath == nil ? "arrow.down" : "play.fill")
                .font(.title2).foregroundStyle(.white)
                .frame(width: 52, height: 52)
                .glassEffect(.regular.interactive(), in: .circle)
        } else if media.failed {
            Label(t(.tapToRetry), systemImage: "exclamationmark.triangle").padding(8).glassEffect()
        }
    }
}

private struct DownloadProgress: View {
    /// The phone is uploading the file again.
    let isReuploading: Bool

    var body: some View {
        VStack(spacing: 8) {
            ProgressView().controlSize(.large)
                .padding(10).glassEffect(.regular, in: .circle)
            if isReuploading {
                Text(t(.askingPhone)).font(.caption)
                    .padding(.horizontal, 8).padding(.vertical, 3)
                    .glassEffect(.regular, in: .capsule)
            }
        }
    }
}
