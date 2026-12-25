import Observation
import XatCore

/// The audio that is playing.
@MainActor
@Observable
final class PlayerModel {
    private var playback = PlaybackState(playingId: nil, paused: false, position: 0, duration: 0)
    private let core: any CoreProtocol
    private let openChat: OpenChat

    init(core: any CoreProtocol, openChat: OpenChat) {
        self.core = core
        self.openChat = openChat
    }

    func refresh() {
        playback = core.playback()
    }

    var isPaused: Bool { playback.paused }
    /// Seconds played.
    var position: Double { playback.position }
    /// The part played, from 0 to 1.
    var progress: Double { playback.duration > 0 ? min(playback.position / playback.duration, 1) : 0 }

    /// Whether the audio of this message is the one playing, or paused.
    func isCurrent(_ message: MessageItem) -> Bool {
        playback.playingId == message.id
    }

    func toggle(_ message: MessageItem) {
        if let chat = openChat.id { core.playOrPause(chat: chat, id: message.id) }
    }

    /// Seek within a message; starts it first if another one (or none) is playing.
    func seek(_ message: MessageItem, to fraction: Double) {
        if let chat = openChat.id { core.playFrom(chat: chat, id: message.id, fraction: fraction) }
    }
}
