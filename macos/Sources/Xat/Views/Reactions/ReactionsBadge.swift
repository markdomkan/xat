import SwiftUI
import XatCore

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
            emojis
                // In a narrow window it goes past the bubble instead of drawing one emoji over another.
                .fixedSize()
                .padding(.horizontal, 7)
                .padding(.vertical, 2)
                .background(Color(nsColor: .windowBackgroundColor), in: Capsule())
                .overlay {
                    Capsule().strokeBorder(
                        message.reactions.contains(where: \.mine) ? .brand : Color.secondary.opacity(0.3))
                }
                .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .help(t(.seeWhoReacted))
        .popover(isPresented: $showsPeople, arrowEdge: .bottom) {
            ReactionPeople(message: message) { showsPeople = false }
        }
    }

    private var emojis: some View {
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
                                model.conversation.react(to: message, with: reaction.emoji)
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
