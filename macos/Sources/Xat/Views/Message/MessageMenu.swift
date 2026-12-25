import AppKit
import SwiftUI
import XatCore

/// What can be done with a message, in its context menu.
struct MessageMenu: View {
    @Environment(AppModel.self) private var model
    let message: MessageItem
    @Binding var isPicking: Bool
    @Binding var deleting: MessageItem?

    var body: some View {
        if message.canReply {
            Button(t(.reply), systemImage: "arrowshape.turn.up.left") { model.composer.startReply(to: message) }
        }
        if message.canReact {
            Button(t(.reactEllipsis), systemImage: "face.smiling") { isPicking = true }
        }
        if !message.deleted { contentItems }
        if message.canEdit {
            Button(t(.edit), systemImage: "pencil") { model.composer.startEdit(of: message) }
        }
        Divider()
        Button(t(.delete), systemImage: "trash", role: .destructive) { deleting = message }
    }

    @ViewBuilder private var contentItems: some View {
        if let label = message.media?.transcribe {
            Button(label, systemImage: "text.quote") { model.files.transcribe(message) }
        }
        if let text = message.text.isEmpty ? message.media?.transcript : message.text {
            Button(t(.copy), systemImage: "doc.on.doc") { NSPasteboard.general.copy(text) }
        }
        if let url = linkURL {
            Button(t(.openLink), systemImage: "safari") { NSWorkspace.shared.open(url) }
            Button(t(.copyLink), systemImage: "link") { NSPasteboard.general.copy(url.absoluteString) }
        }
    }

    private var linkURL: URL? {
        message.link.flatMap { URL(string: $0.url) } ?? LinkedText.firstURL(in: message.text)
    }
}
