import Foundation
import Observation

/// What the user can choose to read Xat in. The raw value is the code of the language.
enum AppLanguage: String, CaseIterable, Identifiable {
    case system = ""
    case catalan = "ca"
    case spanish = "es"
    case english = "en"

    var id: Self { self }

    var name: String {
        switch self {
        case .system: t(.systemLanguage)
        case .catalan: t(.catalanName)
        case .spanish: t(.spanishName)
        case .english: t(.englishName)
        }
    }
}

/// The language of the app. It is the setting that System Settings has for one app, so both say the
/// same, and macOS reads it when the app starts.
@MainActor
@Observable
final class LanguageModel {
    private static let key = "AppleLanguages"

    var choice: AppLanguage {
        didSet { save() }
    }

    /// The app is still in the language it started with.
    var needsRestart: Bool { choice != atLaunch }

    private let atLaunch: AppLanguage
    private let defaults: UserDefaults

    /// `domain` is where `defaults` writes: the settings of this app, without those of the system.
    init(defaults: UserDefaults = .standard, domain: String = Bundle.main.bundleIdentifier ?? "Xat") {
        self.defaults = defaults
        let languages = defaults.persistentDomain(forName: domain)?[Self.key] as? [String]
        let code = languages?.first?.prefix { $0 != "-" && $0 != "_" }
        atLaunch = code.flatMap { AppLanguage(rawValue: String($0)) } ?? .system
        choice = atLaunch
    }

    private func save() {
        if choice == .system {
            defaults.removeObject(forKey: Self.key)
        } else {
            defaults.set([choice.rawValue], forKey: Self.key)
        }
    }
}
