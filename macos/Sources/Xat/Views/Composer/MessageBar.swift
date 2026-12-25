import AppKit
import SwiftUI

/// The text box, with the buttons to attach files, record a voice note and send.
struct MessageBar: View {
    @Environment(AppModel.self) private var model

    private var composer: ComposerModel { model.composer }
    private var isEditing: Bool { composer.editing != nil }

    var body: some View {
        HStack(alignment: .bottom, spacing: 10) {
            if !isEditing, model.conversation.canAttach {
                GlassCircleButton(systemImage: "plus", help: t(.attachHint), action: pickFiles)
                    .font(.system(size: 16, weight: .semibold))
            }
            HStack(alignment: .bottom, spacing: 6) {
                MessageField()
                if composer.canSend || isEditing {
                    sendButton
                } else if model.conversation.canAttach {
                    recordButton
                }
            }
            .padding(.leading, 14)
            .padding(.trailing, 5)
            .frame(minHeight: 34)
            .glassEffect(.regular, in: .rect(cornerRadius: 18, style: .continuous))
        }
        .animation(.snappy(duration: 0.2), value: composer.canSend)
    }

    private var sendButton: some View {
        Button {
            composer.send()
        } label: {
            Image(systemName: isEditing ? "checkmark.circle.fill" : "arrow.up.circle.fill")
                .font(.system(size: 26))
                .symbolRenderingMode(.palette)
                .foregroundStyle(.white, .brand)
        }
        .buttonStyle(.plain)
        .keyboardShortcut(.return, modifiers: .command)
        .padding(.bottom, 3)
        .transition(.scale.combined(with: .opacity))
    }

    private var recordButton: some View {
        Button {
            model.voice.record()
        } label: {
            Image(systemName: "waveform").font(.system(size: 17, weight: .medium))
                .foregroundStyle(.secondary)
                .frame(width: 26, height: 30)
        }
        .buttonStyle(.plain)
        .help(t(.recordVoice))
        .padding(.bottom, 1)
    }

    private func pickFiles() {
        let panel = NSOpenPanel()
        panel.allowsMultipleSelection = true
        panel.canChooseDirectories = false
        panel.message = t(.chooseFiles)
        if panel.runModal() == .OK { composer.attachments += panel.urls }
    }
}
