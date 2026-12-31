import SwiftUI
import XatCore

/// The channels: link an account in one, or log out of it.
struct ChannelSettings: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        Form {
            ForEach(model.accounts.all, id: \.channel) { ChannelLine(account: $0) }
        }
        .formStyle(.grouped)
        .fixedSize(horizontal: false, vertical: true)
        .sheet(isPresented: .constant(model.accounts.isLinkingAnother)) {
            if let account = model.accounts.linking {
                PairingView(account: account).frame(width: 820, height: 460).tint(.brand)
            }
        }
    }
}

private struct ChannelLine: View {
    let account: AccountItem
    @Environment(AppModel.self) private var model
    @State private var confirmsLogOut = false

    var body: some View {
        HStack(spacing: 12) {
            ChannelIcon(name: account.name, color: account.color, size: 32)
            VStack(alignment: .leading, spacing: 2) {
                Text(account.name)
                Text(account.statusText).font(.callout).foregroundStyle(.secondary)
            }
            Spacer(minLength: 8)
            action
        }
        .padding(.vertical, 4)
        .confirmationDialog(t(.logOutTitle, account.name), isPresented: $confirmsLogOut) {
            Button(t(.logOut), role: .destructive) { model.accounts.logOut(account) }
        } message: {
            Text(account.logOutWarning)
        }
    }

    @ViewBuilder private var action: some View {
        switch account.status {
        case .syncing, .connected, .disconnected:
            Button(t(.logOutEllipsis), role: .destructive) { confirmsLogOut = true }
        case .unlinked:
            Button(t(.addChannel)) { model.accounts.link(account) }
        case .starting, .linking, .qr, .qrExpired, .unlinking:
            ProgressView().controlSize(.small)
        }
    }
}
