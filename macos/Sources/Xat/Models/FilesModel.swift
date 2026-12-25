import Foundation
import Observation
import XatCore

/// The files of the messages of the open chat.
@MainActor
@Observable
final class FilesModel {
    /// Photo or video shown in Quick Look.
    var preview: URL?

    private let core: any CoreProtocol
    private let openChat: OpenChat
    /// Opens a document with its app.
    private let openDocument: (URL) -> Void

    init(core: any CoreProtocol, openChat: OpenChat, openDocument: @escaping (URL) -> Void) {
        self.core = core
        self.openChat = openChat
        self.openDocument = openDocument
    }

    /// Show the files that the core has just downloaded for the user.
    func refresh() {
        guard let chat = openChat.id else { return }
        for file in core.takeFilesToOpen(chat: chat) { show(file) }
    }

    private func show(_ file: FileItem) {
        let url = URL(fileURLWithPath: file.path)
        if file.kind == .document { openDocument(url) } else { preview = url }
    }

    /// Open the file of a message; the core downloads it first if needed.
    func open(_ message: MessageItem) {
        if let chat = openChat.id { core.openFile(chat: chat, id: message.id) }
    }

    /// The message is on screen: the core downloads its picture.
    func seen(_ message: MessageItem) {
        if let chat = openChat.id { core.messageSeen(chat: chat, id: message.id) }
    }

    /// Write down what an audio says.
    func transcribe(_ message: MessageItem) {
        if let chat = openChat.id { core.transcribe(chat: chat, id: message.id) }
    }
}
