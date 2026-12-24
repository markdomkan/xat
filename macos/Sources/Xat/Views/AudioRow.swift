import SwiftUI
import XatCore

struct AudioRow: View {
    @Environment(AppModel.self) private var model
    let message: MessageItem
    let media: MediaItem
    let onBlue: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            player
            if let text = media.transcript ?? media.transcribing {
                Text(text)
                    .foregroundStyle(onBlue ? .white : .primary)
                    .opacity(media.transcript == nil ? 0.7 : 1)
                    .textSelection(.enabled)
                    .frame(maxWidth: 270, alignment: .leading)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }

    @ViewBuilder private var player: some View {
        let playing = model.playback.playingId == message.id
        let progress =
            playing && model.playback.duration > 0 ? min(model.playback.position / model.playback.duration, 1) : 0
        let tint: Color = onBlue ? .white : accent
        HStack(spacing: 10) {
            Button {
                model.togglePlay(message)
            } label: {
                Group {
                    if media.downloading {
                        ProgressView().controlSize(.small)
                    } else {
                        Image(systemName: playing && !model.playback.paused ? "pause.fill" : "play.fill")
                            .font(.system(size: 15, weight: .semibold))
                            .contentTransition(.symbolEffect(.replace))
                    }
                }
                .frame(width: 22, height: 22)
                .foregroundStyle(tint)
            }
            .buttonStyle(.plain)
            Waveform(levels: Array(media.waveform), seed: message.id, progress: progress, tint: tint) { fraction in
                model.seek(message, to: fraction)
            }
            .frame(minWidth: 40, idealWidth: 170, maxWidth: 170)
            .frame(height: 26)
            Text(
                media.askingPhone
                    ? t(.askingPhone)
                    : media.failed ? t(.failed) : duration(playing ? UInt32(model.playback.position) : media.seconds)
            )
            .font(.caption.monospacedDigit())
            .foregroundStyle(onBlue ? .white.opacity(0.85) : .secondary)
            .frame(minWidth: 30, alignment: .leading)
        }
    }
}

/// Voice-note waveform from the message's real levels; click or drag to seek.
struct Waveform: View {
    let levels: [UInt8]
    let seed: String
    let progress: Double
    let tint: Color
    let onSeek: (Double) -> Void
    @State private var dragging: Double?

    private let maxBars = 36
    private let gap: CGFloat = 2
    private let minBarWidth: CGFloat = 1.5

    var body: some View {
        let shown = dragging ?? progress
        GeometryReader { geo in
            let bars = resampled(to: barCount(in: geo.size.width))
            let w = max(minBarWidth, (geo.size.width - CGFloat(bars.count - 1) * gap) / CGFloat(bars.count))
            HStack(alignment: .center, spacing: gap) {
                ForEach(bars.indices, id: \.self) { i in
                    Capsule()
                        .fill((Double(i) + 0.5) / Double(bars.count) <= shown ? tint : tint.opacity(0.35))
                        .frame(width: w, height: max(3, geo.size.height * bars[i]))
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .contentShape(.rect)
            .gesture(
                DragGesture(minimumDistance: 0)
                    .onChanged { v in dragging = min(max(v.location.x / geo.size.width, 0), 1) }
                    .onEnded { v in
                        let f = min(max(v.location.x / geo.size.width, 0), 1)
                        dragging = nil
                        onSeek(f)
                    }
            )
        }
    }

    /// Fewer bars when there is no room for all of them.
    private func barCount(in width: CGFloat) -> Int {
        min(maxBars, max(1, Int((width + gap) / (minBarWidth + gap))))
    }

    /// Real levels squeezed to `barCount` bars (peak per bucket); a stable placeholder until they're known.
    private func resampled(to barCount: Int) -> [CGFloat] {
        guard !levels.isEmpty else {
            var h: UInt64 = 1_469_598_103_934_665_603
            for b in seed.utf8 { h = (h ^ UInt64(b)) &* 1_099_511_628_211 }
            return (0..<barCount).map { _ in
                h = h &* 6_364_136_223_846_793_005 &+ 1_442_695_040_888_963_407
                return 0.15 + CGFloat((h >> 33) % 300) / 1000
            }
        }
        let peak = CGFloat(max(levels.max() ?? 1, 1))
        return (0..<barCount).map { i in
            let lo = i * levels.count / barCount
            let hi = max(lo + 1, (i + 1) * levels.count / barCount)
            let v = CGFloat(levels[lo..<min(hi, levels.count)].max() ?? 0)
            return max(0.12, v / peak)
        }
    }
}
