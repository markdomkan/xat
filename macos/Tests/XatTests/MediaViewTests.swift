import SwiftUI
import Testing

@testable import Xat
@testable import XatCore

@MainActor
struct MediaViewTests {
    /// What is left for a photo in a group with the smallest window (760) and the widest sidebar (420): without
    /// the margins of the list (14 + 14), the avatar (28), the free side (90) and the gaps between them (6 + 6).
    private let narrow: CGFloat = 182
    /// The same inside a bubble, without its margins (12 + 12).
    private let narrowBubble: CGFloat = 158
    private let model = AppModel(core: FakeCore()) { _ in }

    /// The size that the photo, audio or document takes on its own.
    private func mediaSize(_ media: MediaItem, offered width: CGFloat) -> CGSize {
        let view = MediaView(message: message("m", ""), media: media)
        return NSHostingController(rootView: view.environment(model))
            .sizeThatFits(in: CGSize(width: width, height: 10_000))
    }

    // The bubble hides from the row that its content is too wide, so each one is measured on its own.
    @Test(arguments: [MediaType.image, .sticker, .video, .gif])
    func photosAndVideosFitInTheNarrowestConversation(kind: MediaType) {
        #expect(mediaSize(media(kind), offered: narrow).width <= narrow)
    }

    @Test(arguments: [MediaType.voice, .audio, .document])
    func audioAndDocumentsFitInTheNarrowestBubble(kind: MediaType) {
        #expect(mediaSize(media(kind), offered: narrowBubble).width <= narrowBubble)
    }

    @Test func aLinkCardFitsInTheNarrowestBubble() {
        let link = LinkItem(
            url: "https://example.com", domain: "example.com", title: "A long title that needs more than one line",
            description: "", thumbPath: nil, thumbWide: false)
        let card = NSHostingController(rootView: LinkCard(link: link, inOutgoing: false))
        #expect(card.sizeThatFits(in: CGSize(width: narrowBubble, height: 10_000)).width <= narrowBubble)
    }

    @Test func aPhotoKeepsItsShapeWhenItShrinks() {
        let size = mediaSize(media(.image), offered: 160)
        #expect(abs(size.width - 160) < 1)
        #expect(abs(size.height - 120) < 1)
    }

    @Test func mediaKeepsItsFullSizeWhenThereIsRoom() {
        let photo = mediaSize(media(.image), offered: 600)
        #expect(abs(photo.width - 320) < 1)
        #expect(abs(photo.height - 240) < 1)
        let audio = mediaSize(media(.voice), offered: 600)
        #expect(audio.width >= 170 + 22 + 30 + 20)
    }

    @Test func theTextOfAnAudioWrapsUnderIt() {
        let text = String(repeating: "one word after another ", count: 20)
        let plain = mediaSize(media(.voice), offered: 600)
        let written = mediaSize(media(.voice, transcript: text), offered: 600)
        #expect(written.height > plain.height + 60 && written.width <= 300)
    }

    private func media(_ kind: MediaType, transcript: String? = nil) -> MediaItem {
        MediaItem(
            kind: kind, fileName: kind == .document ? "Presupuesto de la reforma de la cocina.pdf" : nil,
            size: 1_200_000, width: 1600, height: 1200, seconds: 42, thumbPath: nil, waveform: Data([10, 60, 100, 30]),
            localPath: nil, downloading: false, askingPhone: false, failed: false,
            transcript: transcript, transcribing: nil, transcribe: nil)
    }
}
