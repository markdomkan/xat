import QuickLook
import SwiftUI
import XatCore

struct ConversationView: View {
    @Environment(AppModel.self) private var model
    @State private var deleting: MessageItem?

    var body: some View {
        @Bindable var files = model.files
        MessageList(deleting: $deleting)
            .swipesToReply()
            .safeAreaInset(edge: .bottom) { Composer() }
            .navigationTitle(model.conversation.header?.name ?? "")
            .toolbar(removing: .title)
            .toolbar {
                ToolbarItem(placement: .principal) {
                    if let header = model.conversation.header, let chat = model.selected {
                        ConversationTitle(chat: chat, header: header)
                    }
                }
            }
            .quickLookPreview($files.preview)
            .takesDroppedFiles()
            .confirmationDialog(
                t(.deleteTitle), isPresented: Binding(get: { deleting != nil }, set: { if !$0 { deleting = nil } }),
                presenting: deleting
            ) { message in
                if message.canDeleteForEveryone {
                    Button(t(.deleteForEveryone), role: .destructive) { model.conversation.deleteForEveryone(message) }
                }
                Button(t(.deleteForMe), role: .destructive) { model.conversation.deleteForMe(message) }
                Button(t(.cancel), role: .cancel) {}
            }
    }
}

/// Who the chat is with, in the toolbar.
private struct ConversationTitle: View {
    let chat: String
    let header: ChatHeader

    var body: some View {
        HStack(spacing: 8) {
            Avatar(id: chat, name: header.name, path: header.avatarPath, size: 26, isGroup: header.isGroup)
            VStack(alignment: .leading, spacing: 0) {
                Text(header.name).font(.headline).lineLimit(1)
                if !header.subtitle.isEmpty {
                    Text(header.subtitle).font(.caption).foregroundStyle(.secondary).lineLimit(1)
                }
            }
        }
        .padding(.horizontal, 6)
    }
}
