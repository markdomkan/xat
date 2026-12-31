import SwiftUI
import XatCore

/// The first screen without any account: where to get in.
struct ChannelChooser: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        VStack(spacing: 24) {
            VStack(spacing: 8) {
                Text(t(.chooseChannel)).font(.largeTitle.bold())
                if model.accounts.all.count > 1 {
                    Text(t(.addMoreChannels)).font(.title3).foregroundStyle(.secondary)
                }
            }
            VStack(spacing: 12) {
                ForEach(model.accounts.all, id: \.channel) { ChannelCard(account: $0) }
            }
            .frame(width: 460)
        }
        .padding(40)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

private struct ChannelCard: View {
    let account: AccountItem
    @Environment(AppModel.self) private var model

    var body: some View {
        HStack(spacing: 14) {
            ChannelIcon(name: account.name, color: account.color, size: 40)
            VStack(alignment: .leading, spacing: 2) {
                Text(account.name).font(.headline)
                Text(detail).font(.callout).foregroundStyle(.secondary)
            }
            Spacer(minLength: 8)
            if account.status == .unlinking {
                ProgressView().controlSize(.small)
            } else {
                Button(t(.continueWithChannel)) { model.accounts.link(account) }
                    .buttonStyle(.borderedProminent)
                    .controlSize(.large)
            }
        }
        .padding(16)
        .background(.quaternary.opacity(0.5), in: .rect(cornerRadius: 14))
    }

    private var detail: String {
        account.status == .unlinked(byService: true) ? account.statusText : account.summary
    }
}
