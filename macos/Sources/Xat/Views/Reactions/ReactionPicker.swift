import SwiftUI
import XatCore

/// Smiley beside a bubble that opens the emojis to react with.
struct ReactButton: View {
    let message: MessageItem
    @Binding var isPicking: Bool

    var body: some View {
        Button {
            isPicking = true
        } label: {
            Image(systemName: "face.smiling")
                .font(.system(size: 15))
                .foregroundStyle(.secondary)
                .frame(width: 26, height: 26)
                .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .help(t(.react))
        .accessibilityLabel(t(.react))
        .popover(isPresented: $isPicking, arrowEdge: .top) {
            ReactionPicker(message: message) { isPicking = false }
        }
    }
}

/// The most common emojis, and all the others behind the plus button.
private struct ReactionPicker: View {
    @Environment(AppModel.self) private var model
    let message: MessageItem
    let close: () -> Void

    @State private var showsAll = false
    @State private var query = ""
    @State private var groups: [EmojiGroup] = []
    @FocusState private var isSearching: Bool

    var body: some View {
        VStack(spacing: 8) {
            HStack(spacing: 4) {
                ForEach(model.conversation.quickReactions, id: \.self) { emoji in
                    choice(emoji, name: emoji, size: 24)
                }
                if !showsAll { moreButton }
            }
            if showsAll {
                TextField(t(.searchEmoji), text: $query)
                    .textFieldStyle(.roundedBorder)
                    .focused($isSearching)
                    .onChange(of: query) { _, text in groups = model.conversation.emojis(matching: text) }
                allEmojis
            }
        }
        .padding(10)
    }

    private var moreButton: some View {
        Button {
            groups = model.conversation.emojis(matching: "")
            showsAll = true
            isSearching = true
        } label: {
            Image(systemName: "plus")
                .font(.system(size: 14, weight: .medium))
                .foregroundStyle(.secondary)
                .frame(width: 34, height: 34)
                .background(.quaternary, in: Circle())
                .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .help(t(.moreEmojis))
        .accessibilityLabel(t(.moreEmojis))
    }

    private var allEmojis: some View {
        ScrollView {
            LazyVGrid(columns: Array(repeating: GridItem(.fixed(34), spacing: 2), count: 8), spacing: 2) {
                ForEach(groups, id: \.name) { group in
                    Section {
                        ForEach(group.emojis, id: \.emoji) { item in
                            choice(item.emoji, name: item.name, size: 22)
                        }
                    } header: {
                        Text(group.name)
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(.secondary)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(.top, 6)
                    }
                }
            }
            if groups.isEmpty {
                Text(t(.noEmojiFound)).foregroundStyle(.secondary).padding(.top, 40)
            }
        }
        .frame(width: 300, height: 260)
    }

    private func choice(_ emoji: String, name: String, size: CGFloat) -> some View {
        Button {
            model.conversation.react(to: message, with: emoji)
            close()
        } label: {
            Text(emoji)
                .font(.system(size: size))
                .frame(width: 34, height: 34)
                .background {
                    if message.isMyReaction(emoji) { Circle().fill(.brand.opacity(0.3)) }
                }
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .help(name)
        .accessibilityLabel(name)
    }
}
