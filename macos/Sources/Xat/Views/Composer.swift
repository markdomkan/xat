import AppKit
import SwiftUI
import UniformTypeIdentifiers

struct Composer: View {
    @Environment(AppModel.self) private var model
    @FocusState private var focused: Bool
    @State private var selection: TextSelection?

    private var composer: ComposerModel { model.composer }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let editing = composer.editing {
                HStack(spacing: 6) {
                    Image(systemName: "pencil").foregroundStyle(accent)
                    Text(t(.editing)).font(.callout.bold()).foregroundStyle(accent)
                    Text(editing.text).lineLimit(1).foregroundStyle(.secondary)
                    Spacer()
                    Button(t(.cancel), systemImage: "xmark.circle.fill") { composer.cancelEdit() }
                        .labelStyle(.iconOnly).buttonStyle(.plain).foregroundStyle(.secondary)
                        // Esc closes the list of people first.
                        .keyboardShortcut(composer.suggestions == nil ? KeyboardShortcut(.escape, modifiers: []) : nil)
                }
                .padding(.horizontal, 14).padding(.vertical, 8)
                .glassEffect(.regular, in: .capsule)
            }
            if let reply = composer.replyingTo {
                ReplyBanner(message: reply)
            }
            if let suggestions = composer.suggestions {
                MentionList(suggestions: suggestions)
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
            if composer.editing == nil, model.canAttach {
                Button {
                    pickFiles()
                } label: {
                    Image(systemName: "plus").font(.system(size: 16, weight: .semibold))
                        .frame(width: 34, height: 34)
                }
                .buttonStyle(.plain)
                .glassEffect(.regular.interactive(), in: .circle)
                .help(t(.attachHint))
            }
            HStack(alignment: .bottom, spacing: 6) {
                TextField(
                    composer.attachments.isEmpty
                        ? (composer.replyingTo == nil ? t(.messagePlaceholder) : t(.reply)) : t(.addCaption),
                    text: $composer.draft, selection: $selection, axis: .vertical
                )
                .textFieldStyle(.plain)
                .lineLimit(1...8)
                .padding(.vertical, 8)
                .focused($focused)
                .onSubmit {
                    if composer.suggestions != nil { composer.mention() } else { composer.send() }
                }
                .onChange(of: selection) { _, _ in composer.cursor = cursorInTextBox() }
                .onChange(of: composer.cursorMove) { _, new in move(to: new) }
                .onKeyPress(keys: [.upArrow, .downArrow, .tab, .escape]) { mentionKey($0.key) }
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
                } else if model.canAttach {
                    Button {
                        model.recordVoice()
                    } label: {
                        Image(systemName: "waveform").font(.system(size: 17, weight: .medium))
                            .foregroundStyle(.secondary)
                            .frame(width: 26, height: 30)
                    }
                    .buttonStyle(.plain)
                    .help(t(.recordVoice))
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

    /// The keys that drive the list of people to mention, while it is shown.
    private func mentionKey(_ key: KeyEquivalent) -> KeyPress.Result {
        guard composer.suggestions != nil else { return .ignored }
        switch key {
        case .upArrow: composer.moveSuggestion(by: -1)
        case .downArrow: composer.moveSuggestion(by: 1)
        case .escape: composer.dismissSuggestions()
        default: composer.mention()
        }
        return .handled
    }

    /// Where the cursor is, in UTF-16 units. Asked to the text box: an index of `selection` can belong
    /// to a newer text than the draft, and reading it against the draft crashes after an accent or emoji.
    private func cursorInTextBox() -> Int? {
        let editor = NSApp.windows.lazy.compactMap { $0.firstResponder as? NSTextView }.first
        return editor.map { NSMaxRange($0.selectedRange()) }
    }

    private func move(to cursor: Int?) {
        guard let cursor else { return }
        focused = true
        selection = TextSelection(insertionPoint: String.Index(utf16Offset: cursor, in: composer.draft))
        composer.cursorMoved()
    }

    private func pickFiles() {
        let panel = NSOpenPanel()
        panel.allowsMultipleSelection = true
        panel.canChooseDirectories = false
        panel.message = t(.chooseFiles)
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
