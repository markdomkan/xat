import XatCore

extension MediaType {
    var isVideo: Bool { self == .video || self == .gif }
    /// Shown as a picture, and not inside a bubble.
    var isVisual: Bool { isVideo || self == .image || self == .sticker }
}

extension MessageItem {
    /// The photo or video above the bubble.
    var visualMedia: MediaItem? { deleted ? nil : media.flatMap { $0.kind.isVisual ? $0 : nil } }
    /// The audio or document inside the bubble.
    var bubbleMedia: MediaItem? { deleted ? nil : media.flatMap { $0.kind.isVisual ? nil : $0 } }
    var hasBubble: Bool { !text.isEmpty || bubbleMedia != nil }
}
