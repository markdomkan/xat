import SwiftUI

/// The Settings window (⌘,).
struct SettingsView: View {
    @Environment(AppModel.self) private var model
    @State private var confirmsLogOut = false

    var body: some View {
        Form {
            Section {
                LabeledContent("Version", value: model.version)
            }
            Section {
                Button("Log Out…", role: .destructive) { confirmsLogOut = true }
                    .disabled(!model.canLogOut)
            }
        }
        .formStyle(.grouped)
        .frame(width: 380)
        .fixedSize(horizontal: false, vertical: true)
        .confirmationDialog("Log out of Xat?", isPresented: $confirmsLogOut) {
            Button("Log Out", role: .destructive) { model.logOut() }
        } message: {
            Text(model.logOutWarning)
        }
    }
}
