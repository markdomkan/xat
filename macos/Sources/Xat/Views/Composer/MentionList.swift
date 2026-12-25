import SwiftUI
import XatCore

/// The people of the group that fit the `@` being typed.
struct MentionList: View {
    @Environment(AppModel.self) private var model
    let suggestions: MentionSuggestions

    private static let rowHeight: CGFloat = 36
    /// More people scroll.
    private static let visibleRows = 5

    var body: some View {
        let selected = model.composer.mentions.selectedIndex
        ScrollViewReader { proxy in
            ScrollView {
                LazyVStack(spacing: 0) {
                    ForEach(Array(suggestions.people.enumerated()), id: \.element.id) { index, person in
                        row(person, isSelected: index == selected)
                    }
                }
            }
            .onChange(of: selected) { _, index in proxy.scrollTo(suggestions.people[index].id) }
        }
        .frame(height: Self.rowHeight * CGFloat(min(suggestions.people.count, Self.visibleRows)))
        .padding(6)
        .glassEffect(.regular, in: .rect(cornerRadius: 16, style: .continuous))
    }

    private func row(_ person: MentionCandidate, isSelected: Bool) -> some View {
        Button {
            model.composer.mention(person)
        } label: {
            HStack(spacing: 8) {
                Avatar(id: person.avatarId, name: person.name, path: person.avatarPath, size: 26)
                Text(person.name).lineLimit(1)
                Spacer(minLength: 8)
                Text(person.number).font(.caption).foregroundStyle(.secondary).lineLimit(1)
            }
            .padding(.horizontal, 8)
            .frame(height: Self.rowHeight)
            .background {
                if isSelected { RoundedRectangle(cornerRadius: 10).fill(.brand.opacity(0.22)) }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .id(person.id)
        .accessibilityAddTraits(isSelected ? .isSelected : [])
    }
}
