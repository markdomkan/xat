import SwiftUI
import XatCore

/// Smiley beside a bubble that opens the emojis to react with.
struct ReactButton: View {
    let message: MessageItem
    @Binding var picking: Bool

    var body: some View {
        Button {
            picking = true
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
        .popover(isPresented: $picking, arrowEdge: .top) {
            ReactionPicker(message: message) { picking = false }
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
    @FocusState private var searching: Bool

    var body: some View {
        VStack(spacing: 8) {
            HStack(spacing: 4) {
                ForEach(model.quickReactions, id: \.self) { emoji in
                    choice(emoji, name: emoji, size: 24)
                }
                if !showsAll {
                    Button {
                        groups = model.emojis(matching: "")
                        showsAll = true
                        searching = true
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
            }
            if showsAll {
                TextField(t(.searchEmoji), text: $query)
                    .textFieldStyle(.roundedBorder)
                    .focused($searching)
                    .onChange(of: query) { _, text in groups = model.emojis(matching: text) }
                allEmojis
            }
        }
        .padding(10)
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
            model.react(to: message, with: emoji)
            close()
        } label: {
            Text(emoji)
                .font(.system(size: size))
                .frame(width: 34, height: 34)
                .background {
                    if message.isMyReaction(emoji) { Circle().fill(accent.opacity(0.3)) }
                }
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .help(name)
        .accessibilityLabel(name)
    }
}

/// The reactions of a message, over the lower edge of its bubble. Click to see whose they are.
struct ReactionsBadge: View {
    let message: MessageItem
    @State private var showsPeople = false

    /// More would not fit under a short message; the list has them all.
    private static let maxShown = 5

    var body: some View {
        Button {
            showsPeople = true
        } label: {
            HStack(spacing: 5) {
                ForEach(message.reactions.prefix(Self.maxShown), id: \.emoji) { reaction in
                    HStack(spacing: 2) {
                        Text(reaction.emoji).font(.system(size: 13))
                        if reaction.names.count > 1 {
                            Text("\(reaction.names.count)").font(.caption2.weight(.medium)).foregroundStyle(.secondary)
                        }
                    }
                }
                if message.reactions.count > Self.maxShown {
                    Text("…").font(.caption2).foregroundStyle(.secondary)
                }
            }
            // In a narrow window it goes past the bubble instead of drawing one emoji over another.
            .fixedSize()
            .padding(.horizontal, 7)
            .padding(.vertical, 2)
            .background(Color(nsColor: .windowBackgroundColor), in: Capsule())
            .overlay {
                Capsule().strokeBorder(
                    message.reactions.contains(where: \.mine) ? accent : Color.secondary.opacity(0.3))
            }
            .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .help(t(.seeWhoReacted))
        .popover(isPresented: $showsPeople, arrowEdge: .bottom) {
            ReactionPeople(message: message) { showsPeople = false }
        }
    }
}

/// Who reacted with each emoji. Ours can be removed.
private struct ReactionPeople: View {
    @Environment(AppModel.self) private var model
    let message: MessageItem
    let close: () -> Void

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 8) {
                ForEach(message.reactions, id: \.emoji) { reaction in
                    HStack(alignment: .firstTextBaseline, spacing: 10) {
                        Text(reaction.emoji).font(.system(size: 18))
                        VStack(alignment: .leading, spacing: 3) {
                            ForEach(Array(reaction.names.enumerated()), id: \.offset) { _, name in
                                Text(name).lineLimit(1).help(name)
                            }
                        }
                        Spacer(minLength: 12)
                        if reaction.mine {
                            Button(t(.remove)) {
                                model.react(to: message, with: reaction.emoji)
                                close()
                            }
                            .controlSize(.small)
                        }
                    }
                }
            }
            .padding(12)
        }
        .frame(minWidth: 200, maxWidth: 320, maxHeight: 300)
        .fixedSize(horizontal: true, vertical: true)
    }
}
