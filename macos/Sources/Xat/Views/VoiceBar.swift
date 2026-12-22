import SwiftUI

struct VoiceBar: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        let r = model.voice.recording
        let previewing = model.playback.playingId == "__voice_preview__"
        HStack(spacing: 10) {
            Button {
                model.voice.discard()
            } label: {
                Image(systemName: "trash").frame(width: 34, height: 34)
            }
            .buttonStyle(.plain).foregroundStyle(.red)
            .glassEffect(.regular.interactive(), in: .circle)
            .help("Discard")

            HStack(spacing: 10) {
                if r.paused {
                    Button {
                        model.voice.togglePreview()
                    } label: {
                        Image(systemName: previewing && !model.playback.paused ? "pause.fill" : "play.fill")
                            .foregroundStyle(accent).frame(width: 22)
                    }
                    .buttonStyle(.plain)
                    Waveform(
                        levels: model.voice.levels.map { UInt8(min(100, sqrt(max($0, 0)) * 100)) }, seed: "recording",
                        progress: previewing && model.playback.duration > 0
                            ? min(model.playback.position / model.playback.duration, 1) : 0,
                        tint: accent
                    ) { fraction in
                        model.voice.preview(from: fraction)
                    }
                    .frame(height: 24)
                    Text(duration(UInt32(previewing ? model.playback.position : r.seconds))).monospacedDigit()
                    Button {
                        model.recordVoice()
                    } label: {
                        Image(systemName: "mic.fill").foregroundStyle(.red).frame(width: 22)
                    }
                    .buttonStyle(.plain).help("Continue recording")
                } else {
                    Image(systemName: "record.circle.fill").foregroundStyle(.red).symbolEffect(.pulse)
                    Text(duration(UInt32(r.seconds))).monospacedDigit()
                    LiveWaveform(levels: model.voice.levels)
                        .frame(height: 24)
                    Button {
                        model.pauseVoice()
                    } label: {
                        Image(systemName: "pause.fill").foregroundStyle(.red).frame(width: 22)
                    }
                    .buttonStyle(.plain).help("Pause and listen")
                }
                Button {
                    model.sendVoice()
                } label: {
                    Image(systemName: "arrow.up.circle.fill").font(.system(size: 26))
                        .symbolRenderingMode(.palette).foregroundStyle(.white, accent)
                }
                .buttonStyle(.plain).help("Send voice note")
            }
            .padding(.leading, 14).padding(.trailing, 5)
            .frame(minHeight: 34)
            .glassEffect(.regular, in: .capsule)
        }
    }
}

/// Scrolling waveform of the last few seconds of microphone input, newest on the right.
struct LiveWaveform: View {
    let levels: [Float]
    private let barCount = 48

    var body: some View {
        let recent = Array(levels.suffix(barCount))
        let bars = Array(repeating: Float(0), count: barCount - recent.count) + recent
        GeometryReader { geo in
            let gap: CGFloat = 2
            let w = max(1.5, (geo.size.width - CGFloat(barCount - 1) * gap) / CGFloat(barCount))
            HStack(alignment: .center, spacing: gap) {
                ForEach(bars.indices, id: \.self) { i in
                    Capsule()
                        .fill(Color.red.opacity(i < barCount - recent.count ? 0.25 : 0.9))
                        .frame(width: w, height: max(3, geo.size.height * CGFloat(min(1, sqrt(max(bars[i], 0)) * 1.3))))
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .animation(.linear(duration: 0.1), value: levels.count)
        }
    }
}
