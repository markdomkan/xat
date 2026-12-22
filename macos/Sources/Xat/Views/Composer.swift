import AppKit
import SwiftUI
import UniformTypeIdentifiers

struct Composer: View {
    @Environment(AppModel.self) private var model
    @FocusState private var focused: Bool

    private var composer: ComposerModel { model.composer }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let editing = composer.editing {
                HStack(spacing: 6) {
                    Image(systemName: "pencil").foregroundStyle(accent)
                    Text("Editing").font(.callout.bold()).foregroundStyle(accent)
                    Text(editing.text).lineLimit(1).foregroundStyle(.secondary)
                    Spacer()
                    Button("Cancel", systemImage: "xmark.circle.fill") { composer.cancelEdit() }
                        .labelStyle(.iconOnly).buttonStyle(.plain).foregroundStyle(.secondary)
                        .keyboardShortcut(.escape, modifiers: [])
                }
                .padding(.horizontal, 14).padding(.vertical, 8)
                .glassEffect(.regular, in: .capsule)
            }
            if let reply = composer.replyingTo {
                ReplyBanner(message: reply)
            }
            if let link = composer.draftLink {
                DraftLinkBanner(draft: link)
            }
            if !composer.attachments.isEmpty {
                ScrollView(.horizontal) {
                    HStack {
                        ForEach(composer.attachments, id: \.self) { url in
                            HStack(spacing: 6) {
                                Image(systemName: icon(for: url))
                                Text(url.lastPathComponent).lineLimit(1)
                                Button {
                                    composer.attachments.removeAll { $0 == url }
                                } label: {
                                    Image(systemName: "xmark.circle.fill")
                                }
                                .buttonStyle(.plain).foregroundStyle(.secondary)
                            }
                            .padding(.horizontal, 10).padding(.vertical, 6)
                            .glassEffect(.regular, in: .capsule)
                        }
                    }
                }
                .scrollIndicators(.never)
            }
            GlassEffectContainer(spacing: 10) {
                if model.voice.recording.active {
                    VoiceBar()
                } else {
                    inputRow
                }
            }
        }
        .padding(.horizontal, 14)
        .padding(.bottom, 12)
        .padding(.top, 6)
    }

    private var inputRow: some View {
        @Bindable var composer = model.composer
        let canSend = composer.canSend
        return HStack(alignment: .bottom, spacing: 10) {
            if composer.editing == nil {
                Button {
                    pickFiles()
                } label: {
                    Image(systemName: "plus").font(.system(size: 16, weight: .semibold))
                        .frame(width: 34, height: 34)
                }
                .buttonStyle(.plain)
                .glassEffect(.regular.interactive(), in: .circle)
                .help("Attach photos, videos or files (or drop them on the chat)")
            }
            HStack(alignment: .bottom, spacing: 6) {
                TextField(
                    composer.attachments.isEmpty ? (composer.replyingTo == nil ? "Message" : "Reply") : "Add a caption",
                    text: $composer.draft, axis: .vertical
                )
                .textFieldStyle(.plain)
                .lineLimit(1...8)
                .padding(.vertical, 8)
                .focused($focused)
                .onSubmit { composer.send() }
                if canSend || composer.editing != nil {
                    Button {
                        composer.send()
                    } label: {
                        Image(systemName: composer.editing == nil ? "arrow.up.circle.fill" : "checkmark.circle.fill")
                            .font(.system(size: 26))
                            .symbolRenderingMode(.palette)
                            .foregroundStyle(.white, accent)
                    }
                    .buttonStyle(.plain)
                    .keyboardShortcut(.return, modifiers: .command)
                    .padding(.bottom, 3)
                    .transition(.scale.combined(with: .opacity))
                } else {
                    Button {
                        model.recordVoice()
                    } label: {
                        Image(systemName: "waveform").font(.system(size: 17, weight: .medium))
                            .foregroundStyle(.secondary)
                            .frame(width: 26, height: 30)
                    }
                    .buttonStyle(.plain)
                    .help("Record a voice note")
                    .padding(.bottom, 1)
                }
            }
            .padding(.leading, 14)
            .padding(.trailing, 5)
            .frame(minHeight: 34)
            .glassEffect(.regular, in: .rect(cornerRadius: 18, style: .continuous))
        }
        .animation(.snappy(duration: 0.2), value: canSend)
        .onAppear { focused = true }
        .onChange(of: composer.editing?.id) { _, _ in focused = true }
        .onChange(of: composer.replyingTo?.id) { _, _ in focused = true }
    }

    private func pickFiles() {
        let panel = NSOpenPanel()
        panel.allowsMultipleSelection = true
        panel.canChooseDirectories = false
        panel.message = "Choose photos, videos or files to send"
        if panel.runModal() == .OK { composer.attachments += panel.urls }
    }

    private func icon(for url: URL) -> String {
        guard let type = UTType(filenameExtension: url.pathExtension) else { return "doc" }
        if type.conforms(to: .image) { return "photo" }
        if type.conforms(to: .movie) { return "film" }
        if type.conforms(to: .audio) { return "waveform" }
        return "doc"
    }
}
