import SwiftUI
import XatCore

/// The sheet with what is new.
struct NewsView: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        VStack(spacing: 0) {
            Text(t(.whatsNew))
                .font(.title.bold())
                .padding(20)
            ScrollView {
                VStack(alignment: .leading, spacing: 24) {
                    ForEach(model.news.releases, id: \.version) { ReleaseView(release: $0) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 28)
                .padding(.bottom, 20)
            }
            Divider()
            Button(t(.closeNews)) { model.news.dismiss() }
                .keyboardShortcut(.defaultAction)
                .controlSize(.large)
                .padding(16)
        }
        .frame(width: 480, height: 520)
        .onExitCommand { model.news.dismiss() }
    }
}

private struct ReleaseView: View {
    let release: ReleaseItem

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(t(.versionNumber, release.version))
                .font(.subheadline)
                .foregroundStyle(.secondary)
            if !release.summary.isEmpty { Text(release.summary) }
            ForEach(release.sections, id: \.title) { NewsSectionView(section: $0) }
        }
        .textSelection(.enabled)
    }
}

private struct NewsSectionView: View {
    let section: NewsSectionItem

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(section.title).font(.headline)
            ForEach(section.changes, id: \.self) { ChangeRow(change: $0) }
        }
    }
}

private struct ChangeRow: View {
    let change: ChangeItem

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            if !change.subject.isEmpty { Text(change.subject).fontWeight(.semibold) }
            Text(change.detail).foregroundStyle(.secondary)
        }
        .fixedSize(horizontal: false, vertical: true)
    }
}
