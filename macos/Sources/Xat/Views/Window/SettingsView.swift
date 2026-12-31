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
                NewsButton()
                if let updater = Updates.controller {
                    Button(t(.checkForUpdates)) { updater.checkForUpdates(nil) }
                }
            }
            LanguageSection(language: language)
            Section {
                Button(t(.logOutEllipsis), role: .destructive) { confirmsLogOut = true }
                    .disabled(model.accounts.linked.isEmpty)
            }
        }
        .formStyle(.grouped)
        .frame(width: 380)
        .fixedSize(horizontal: false, vertical: true)
        .confirmationDialog(t(.logOutTitle), isPresented: $confirmsLogOut) {
            Button(t(.logOut), role: .destructive) { model.accounts.linked.first.map(model.accounts.logOut) }
        } message: {
            Text(model.accounts.linked.first?.logOutWarning ?? "")
        }
    }
}

/// The list shows in the main window, so it comes to the front.
private struct NewsButton: View {
    @Environment(AppModel.self) private var model
    @Environment(\.openWindow) private var openWindow

    var body: some View {
        Button(t(.showNews)) {
            Task {
                guard await model.news.recall() else { return }
                openWindow(id: "main")
                NSApp.activate()
            }
        }
        // The list is part of the chats, which are not there without an account.
        .disabled(model.news.isLoading || model.accounts.linked.isEmpty)
        if model.news.hasFailed {
            Text(t(.newsUnavailable)).foregroundStyle(.secondary)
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
