import SwiftUI
import Testing

@testable import Xat
@testable import XatCore

@MainActor
struct MessageRowTests {
    /// The smallest window (760) with the widest sidebar (420), without the margins of the list (14 + 14).
    private let narrow: CGFloat = 312
    private let model = AppModel(core: FakeCore()) { _ in }

    /// The size that a message of a group takes when it is offered this width.
    private func rowSize(_ media: MediaItem, fromMe: Bool = false, offered width: CGFloat) -> CGSize {
        var item = message("m", "", fromMe: fromMe, sender: "Ana")
        item.media = media
        let row = MessageRow(
            message: item, isGroup: true, grouping: Grouping(timestamp: false, first: true, last: true),
            deleting: .constant(nil))
        return NSHostingController(rootView: row.environment(model))
            .sizeThatFits(in: CGSize(width: width, height: 10_000))
    }

    /// The size that the photo, audio or document takes on its own.
    private func mediaSize(_ media: MediaItem, offered width: CGFloat) -> CGSize {
        let view = MediaView(message: message("m", ""), media: media)
        return NSHostingController(rootView: view.environment(model))
            .sizeThatFits(in: CGSize(width: width, height: 10_000))
    }

    @Test(arguments: [MediaType.image, .sticker, .video, .gif, .voice, .audio, .document], [true, false])
    func mediaFitsInTheNarrowestConversation(kind: MediaType, fromMe: Bool) {
        #expect(rowSize(media(kind), fromMe: fromMe, offered: narrow).width <= narrow)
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

    private func media(_ kind: MediaType) -> MediaItem {
        MediaItem(
            kind: kind, fileName: kind == .document ? "Presupuesto de la reforma de la cocina.pdf" : nil,
            size: 1_200_000, width: 1600, height: 1200, seconds: 42, thumbPath: nil, waveform: [10, 60, 100, 30],
            localPath: nil, downloading: false, askingPhone: false, failed: false)
    }
}
