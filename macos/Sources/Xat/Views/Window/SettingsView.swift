import SwiftUI
import XatCore

/// The Settings window (⌘,).
struct SettingsView: View {
    let language: LanguageModel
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
            LanguageSection(language: language)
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

private struct LanguageSection: View {
    @Bindable var language: LanguageModel

    var body: some View {
        Section {
            Picker(t(.appLanguage), selection: $language.choice) {
                ForEach(AppLanguage.allCases) { Text($0.name).tag($0) }
            }
            if language.needsRestart {
                LabeledContent(t(.restartForLanguage)) {
                    Button(t(.restart)) { Relaunch.now() }
                }
            }
        }
    }
}
