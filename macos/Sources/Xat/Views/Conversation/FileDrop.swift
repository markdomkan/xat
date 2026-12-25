import SwiftUI
import UniformTypeIdentifiers

extension View {
    /// Files dropped here are attached to the message being written.
    func takesDroppedFiles() -> some View { modifier(FileDrop()) }
}

private struct FileDrop: ViewModifier {
    @Environment(AppModel.self) private var model
    @State private var isTargeted = false

    func body(content: Content) -> some View {
        content
            .onDrop(of: model.conversation.canAttach ? [.fileURL] : [], isTargeted: $isTargeted) { providers in
                providers.forEach(attach)
                return true
            }
            .overlay {
                if isTargeted {
                    RoundedRectangle(cornerRadius: 16)
                        .stroke(.brand, style: StrokeStyle(lineWidth: 3, dash: [8]))
                        .padding(8)
                        .allowsHitTesting(false)
                }
            }
    }

    private func attach(_ provider: NSItemProvider) {
        let composer = model.composer
        _ = provider.loadObject(ofClass: URL.self) { url, _ in
            if let url { Task { @MainActor in composer.attachments.append(url) } }
        }
    }
}
