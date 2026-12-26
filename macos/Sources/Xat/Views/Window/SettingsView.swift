import SwiftUI
import XatCore

/// The Settings window (⌘,).
struct SettingsView: View {
    @Environment(AppModel.self) private var model
    @State private var confirmsLogOut = false

    var body: some View {
        Form {
            Section {
                LabeledContent(t(.version), value: model.version)
                if let updater = Updates.controller {
                    Button(t(.checkForUpdates)) { updater.checkForUpdates(nil) }
                }
            }
            Section {
                Button(t(.logOutEllipsis), role: .destructive) { confirmsLogOut = true }
                    .disabled(!model.account.canLogOut)
            }
        }
        .formStyle(.grouped)
        .frame(width: 380)
        .fixedSize(horizontal: false, vertical: true)
        .confirmationDialog(t(.logOutTitle), isPresented: $confirmsLogOut) {
            Button(t(.logOut), role: .destructive) { model.account.logOut() }
        } message: {
            Text(model.account.logOutWarning)
        }
    }
}
