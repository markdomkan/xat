import SwiftUI
import XatCore

/// The Settings window (⌘,).
struct SettingsView: View {
    let language: LanguageModel

    var body: some View {
        TabView {
            Tab(t(.general), systemImage: "gearshape") { GeneralSettings(language: language) }
            Tab(t(.channels), systemImage: "bubble.left.and.bubble.right") { ChannelSettings() }
        }
        .frame(width: 460)
    }
}

private struct GeneralSettings: View {
    let language: LanguageModel
    @Environment(AppModel.self) private var model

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
        }
        .formStyle(.grouped)
        .fixedSize(horizontal: false, vertical: true)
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
