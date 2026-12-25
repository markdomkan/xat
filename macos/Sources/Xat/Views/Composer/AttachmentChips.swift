import SwiftUI
import UniformTypeIdentifiers

/// The files that go with the message, each with a button to take it out.
struct AttachmentChips: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        ScrollView(.horizontal) {
            HStack {
                ForEach(model.composer.attachments, id: \.self) { url in chip(url) }
            }
        }
        .scrollIndicators(.never)
    }

    private func chip(_ url: URL) -> some View {
        HStack(spacing: 6) {
            Image(systemName: Self.icon(for: url))
            Text(url.lastPathComponent).lineLimit(1)
            DismissButton(title: t(.remove)) { model.composer.attachments.removeAll { $0 == url } }
        }
        .padding(.horizontal, 10).padding(.vertical, 6)
        .glassEffect(.regular, in: .capsule)
    }

    private static func icon(for url: URL) -> String {
        guard let type = UTType(filenameExtension: url.pathExtension) else { return "doc" }
        if type.conforms(to: .image) { return "photo" }
        if type.conforms(to: .movie) { return "film" }
        if type.conforms(to: .audio) { return "waveform" }
        return "doc"
    }
}
