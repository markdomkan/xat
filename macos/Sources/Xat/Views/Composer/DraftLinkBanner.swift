import SwiftUI
import XatCore

/// Preview of the link being typed, as it will be sent; ✕ sends the link as plain text.
struct DraftLinkBanner: View {
    @Environment(AppModel.self) private var model
    let draft: DraftLink

    var body: some View {
        HStack(spacing: 10) {
            if let preview = draft.preview {
                Thumbnail(path: preview.thumbPath, size: 44)
                VStack(alignment: .leading, spacing: 1) {
                    Text(preview.title.isEmpty ? preview.domain : preview.title).font(.callout.weight(.semibold))
                        .lineLimit(1)
                    if !preview.description.isEmpty {
                        Text(preview.description).font(.caption).foregroundStyle(.secondary).lineLimit(1)
                    }
                    Text(preview.domain).font(.caption2).foregroundStyle(.secondary).lineLimit(1)
                }
            } else {
                ProgressView().controlSize(.small)
                Text(t(.loadingPreview)).font(.callout).foregroundStyle(.secondary)
            }
            Spacer(minLength: 0)
            DismissButton(title: t(.removePreview)) { model.composer.link.dismiss() }
                .help(t(.sendWithoutPreview))
        }
        .padding(.horizontal, 12).padding(.vertical, 8)
        .glassEffect(.regular, in: .rect(cornerRadius: 16, style: .continuous))
    }
}
