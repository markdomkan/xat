import SwiftUI
import XatCore

/// An audio or voice note, with its text below once it is written down.
struct AudioRow: View {
    @Environment(AppModel.self) private var model
    let message: MessageItem
    let media: MediaItem
    let style: BubbleStyle

    private var isCurrent: Bool { model.player.isCurrent(message) }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 10) {
                playButton
                Waveform(
                    levels: Array(media.waveform), seed: message.id, progress: isCurrent ? model.player.progress : 0,
                    tint: style.highlight
                ) { fraction in
                    model.player.seek(message, to: fraction)
                }
                .frame(minWidth: 40, idealWidth: 170, maxWidth: 170)
                .frame(height: 26)
                Text(state)
                    .font(.caption.monospacedDigit())
                    .foregroundStyle(style.secondary)
                    .frame(minWidth: 30, alignment: .leading)
            }
            if let text = media.transcript ?? media.transcribing {
                Text(text)
                    .foregroundStyle(style.text)
                    .opacity(media.transcript == nil ? 0.7 : 1)
                    .textSelection(.enabled)
                    .frame(maxWidth: 270, alignment: .leading)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }

    private var playButton: some View {
        Button {
            model.player.toggle(message)
        } label: {
            Group {
                if media.downloading {
                    ProgressView().controlSize(.small)
                } else {
                    Image(systemName: isCurrent && !model.player.isPaused ? "pause.fill" : "play.fill")
                        .font(.system(size: 15, weight: .semibold))
                        .contentTransition(.symbolEffect(.replace))
                }
            }
            .frame(width: 22, height: 22)
            .foregroundStyle(style.highlight)
        }
        .buttonStyle(.plain)
    }

    /// How its download goes, or else its time.
    private var state: String {
        if media.reuploading { return t(.askingPhone) }
        if media.failed { return t(.failed) }
        return .duration(seconds: isCurrent ? UInt32(model.player.position) : media.seconds)
    }
}
