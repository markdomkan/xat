import Observation
import XatCore

/// The voice note being recorded. The functions that can fail return the error for the user.
@MainActor
@Observable
final class VoiceModel {
    private(set) var recording = RecordingState(active: false, paused: false, seconds: 0, level: 0)
    /// Mic levels sampled every 0.1 s while recording, drawn as the live waveform.
    private(set) var levels: [Float] = []

    private var sampling: Task<Void, Never>?
    private let core: any WaCoreProtocol

    init(core: any WaCoreProtocol) {
        self.core = core
    }

    func refresh() {
        recording = core.voiceState()
    }

    /// Start a note, or go on with the paused one.
    func record() -> String? {
        if !recording.active { levels = [] }
        let error = core.voiceRecord()
        refresh()
        startSampling()
        return error
    }

    func pause() -> String? {
        let error = core.voicePause()
        refresh()
        return error
    }

    func discard() {
        core.voiceDiscard()
        levels = []
        refresh()
    }

    func discardIfActive() {
        if recording.active { discard() }
    }

    func send(to chat: String, replyingTo id: String?) -> String? {
        let error = core.voiceSend(jid: chat, replyTo: id)
        levels = []
        refresh()
        return error
    }

    func togglePreview() {
        core.voicePreviewToggle()
    }

    func preview(from fraction: Double) {
        core.voicePreviewFrom(fraction: fraction)
    }

    /// The core doesn't notify the mic level and the time, so ask for them while a note is open.
    private func startSampling() {
        sampling?.cancel()
        sampling = Task {
            while !Task.isCancelled, recording.active {
                try? await Task.sleep(for: .milliseconds(100))
                refresh()
                if recording.active, !recording.paused { levels.append(recording.level) }
            }
        }
    }
}
