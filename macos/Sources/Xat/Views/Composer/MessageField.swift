import AppKit
import SwiftUI

/// The text box. While the list of people to mention is shown, its keys drive the list.
struct MessageField: View {
    @Environment(AppModel.self) private var model
    @FocusState private var isFocused: Bool
    @State private var selection: TextSelection?

    private var composer: ComposerModel { model.composer }

    var body: some View {
        @Bindable var composer = model.composer
        TextField(placeholder, text: $composer.draft, selection: $selection, axis: .vertical)
            .textFieldStyle(.plain)
            .lineLimit(1...8)
            .padding(.vertical, 8)
            .focused($isFocused)
            .onSubmit {
                if composer.mentions.suggestions != nil { composer.mention() } else { composer.send() }
            }
            .onChange(of: selection) { _, _ in composer.cursor = cursorInTextBox() }
            .onChange(of: composer.cursorMove) { _, cursor in move(to: cursor) }
            .onKeyPress(keys: [.upArrow, .downArrow, .tab, .escape]) { mentionKey($0.key) }
            .onAppear { isFocused = true }
            .onChange(of: composer.editing?.id) { _, _ in isFocused = true }
            .onChange(of: composer.replyingTo?.id) { _, _ in isFocused = true }
    }

    private var placeholder: String {
        if !composer.attachments.isEmpty { return t(.addCaption) }
        return composer.replyingTo == nil ? t(.messagePlaceholder) : t(.reply)
    }

    /// The keys that drive the list of people to mention, while it is shown.
    private func mentionKey(_ key: KeyEquivalent) -> KeyPress.Result {
        guard composer.mentions.suggestions != nil else { return .ignored }
        switch key {
        case .upArrow: composer.mentions.moveSelection(by: -1)
        case .downArrow: composer.mentions.moveSelection(by: 1)
        case .escape: composer.mentions.dismiss()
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
        isFocused = true
        selection = TextSelection(insertionPoint: String.Index(utf16Offset: cursor, in: composer.draft))
        composer.cursorMoved()
    }
}
