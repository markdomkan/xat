import SwiftUI

/// In place of the text box while a voice note is recorded.
struct VoiceBar: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        HStack(spacing: 10) {
            GlassCircleButton(systemImage: "trash", help: t(.discard)) { model.voice.discard() }
                .foregroundStyle(.red)
            HStack(spacing: 10) {
                if model.voice.recording.paused {
                    PausedNote()
                } else {
                    RunningNote()
                }
                sendButton
            }
            .padding(.leading, 14).padding(.trailing, 5)
            .frame(minHeight: 34)
            .glassEffect(.regular, in: .capsule)
        }
    }

    private var sendButton: some View {
        Button {
            model.sendVoice()
        } label: {
            Image(systemName: "arrow.up.circle.fill").font(.system(size: 26))
                .symbolRenderingMode(.palette).foregroundStyle(.white, .brand)
        }
        .buttonStyle(.plain).help(t(.sendVoice))
    }
}

/// The note while the microphone is on.
private struct RunningNote: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        Image(systemName: "record.circle.fill").foregroundStyle(.red).symbolEffect(.pulse)
        Text(String.duration(seconds: UInt32(model.voice.recording.seconds))).monospacedDigit()
        LiveWaveform(levels: model.voice.levels).frame(height: 24)
        Button {
            model.voice.pause()
        } label: {
            Image(systemName: "pause.fill").foregroundStyle(.red).frame(width: 22)
        }
        .buttonStyle(.plain).help(t(.pauseAndListen))
    }
}

/// The note while it is paused: it can be listened to, or go on.
private struct PausedNote: View {
    @Environment(AppModel.self) private var model

    private var isPreviewing: Bool { model.voice.recording.previewing }

    var body: some View {
        Button {
            model.voice.togglePreview()
        } label: {
            Image(systemName: isPreviewing && !model.player.isPaused ? "pause.fill" : "play.fill")
                .foregroundStyle(.brand).frame(width: 22)
        }
        .buttonStyle(.plain)
        Waveform(
            levels: model.voice.levels.map(Self.percentage), seed: "recording",
            progress: isPreviewing ? model.player.progress : 0, tint: .brand
        ) { fraction in
            model.voice.preview(from: fraction)
        }
        .frame(height: 24)
        Text(String.duration(seconds: UInt32(seconds))).monospacedDigit()
        Button {
            model.voice.record()
        } label: {
            Image(systemName: "mic.fill").foregroundStyle(.red).frame(width: 22)
        }
        .buttonStyle(.plain).help(t(.continueRecording))
    }

    private var seconds: Double { isPreviewing ? model.player.position : model.voice.recording.seconds }

    /// The square root shows quiet voices too.
    private static func percentage(_ level: Float) -> UInt8 {
        UInt8(min(100, max(level, 0).squareRoot() * 100))
    }
}
