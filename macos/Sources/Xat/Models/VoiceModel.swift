import Observation
import XatCore

/// The voice note being recorded.
@MainActor
@Observable
final class VoiceModel {
    private static let sampleInterval = Duration.milliseconds(100)

    private(set) var recording: RecordingState
    /// Mic levels sampled while recording, drawn as the live waveform.
    private(set) var levels: [Float] = []

    private var sampling: Task<Void, Never>?
    private let core: any CoreProtocol
    private let openChat: OpenChat
    private let toast: ToastModel

    init(core: any CoreProtocol, openChat: OpenChat, toast: ToastModel) {
        self.core = core
        self.openChat = openChat
        self.toast = toast
        recording = core.voiceState()
    }

    func refresh() {
        recording = core.voiceState()
    }

    /// Start a note, or go on with the paused one.
    func record() {
        if !recording.active { levels = [] }
        show(core.voiceRecord())
        refresh()
        startSampling()
    }

    func pause() {
        show(core.voicePause())
        refresh()
    }

    func discard() {
        core.voiceDiscard()
        levels = []
        refresh()
    }

    func discardIfActive() {
        if recording.active { discard() }
    }

    /// Returns whether the note is on its way.
    func send(replyingTo id: String?) -> Bool {
        guard let chat = openChat.id else { return false }
        let error = core.voiceSend(chat: chat, replyTo: id)
        show(error)
        levels = []
        refresh()
        return error == nil
    }

    func togglePreview() {
        core.voicePreviewToggle()
    }

    func preview(from fraction: Double) {
        core.voicePreviewFrom(fraction: fraction)
    }

    private func show(_ error: String?) {
        if let error { toast.show(error) }
    }

    /// The core doesn't notify the mic level and the time, so ask for them while a note is open.
    private func startSampling() {
        sampling?.cancel()
        sampling = Task {
            while !Task.isCancelled, recording.active {
                try? await Task.sleep(for: Self.sampleInterval)
                refresh()
                if recording.active, !recording.paused { levels.append(recording.level) }
            }
        }
    }
}
