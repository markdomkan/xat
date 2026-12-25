import SwiftUI
import XatCore

/// Where messages are written, with what goes with them above.
struct Composer: View {
    @Environment(AppModel.self) private var model

    private var composer: ComposerModel { model.composer }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let editing = composer.editing {
                EditBanner(message: editing)
            }
            if let reply = composer.replyingTo {
                ReplyBanner(message: reply)
            }
            if let suggestions = composer.mentions.suggestions {
                MentionList(suggestions: suggestions)
            }
            if let link = composer.link.card {
                DraftLinkBanner(draft: link)
            }
            if !composer.attachments.isEmpty {
                AttachmentChips()
            }
            GlassEffectContainer(spacing: 10) {
                if model.voice.recording.active {
                    VoiceBar()
                } else {
                    MessageBar()
                }
            }
        }
        .padding(.horizontal, 14)
        .padding(.bottom, 12)
        .padding(.top, 6)
    }
}

/// What is being edited, with a way out.
private struct EditBanner: View {
    @Environment(AppModel.self) private var model
    let message: MessageItem

    var body: some View {
        HStack(spacing: 6) {
            Image(systemName: "pencil").foregroundStyle(.brand)
            Text(t(.editing)).font(.callout.bold()).foregroundStyle(.brand)
            Text(message.text).lineLimit(1).foregroundStyle(.secondary)
            Spacer()
            DismissButton(title: t(.cancel)) { model.composer.cancelEdit() }
                // Esc closes the list of people first.
                .keyboardShortcut(model.composer.mentions.suggestions == nil ? .cancelAction : nil)
        }
        .padding(.horizontal, 14).padding(.vertical, 8)
        .glassEffect(.regular, in: .capsule)
    }
}
