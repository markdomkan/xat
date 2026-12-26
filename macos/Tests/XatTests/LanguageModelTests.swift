import Foundation
import Testing

@testable import Xat

@MainActor
struct LanguageModelTests {
    private let domain = "xat-language-tests-\(UUID().uuidString)"

    private func model() throws -> LanguageModel {
        LanguageModel(defaults: try #require(UserDefaults(suiteName: domain)), domain: domain)
    }

    private func forget() {
        UserDefaults.standard.removePersistentDomain(forName: domain)
    }

    @Test func withoutAChoiceItFollowsTheSystem() throws {
        defer { forget() }
        let model = try model()
        #expect(model.choice == .system)
        #expect(!model.needsRestart)
    }

    @Test func theChoiceIsKeptAndAsksToRestart() throws {
        defer { forget() }
        let first = try model()
        first.choice = .catalan
        #expect(first.needsRestart)
        let next = try model()
        #expect(next.choice == .catalan)
        #expect(!next.needsRestart)
    }

    @Test func goingBackToTheSystemForgetsTheChoice() throws {
        defer { forget() }
        try model().choice = .spanish
        let model = try model()
        model.choice = .system
        #expect(model.needsRestart)
        #expect(try self.model().choice == .system)
    }

    @Test func aRegionSetInSystemSettingsIsTheSameLanguage() throws {
        defer { forget() }
        try #require(UserDefaults(suiteName: domain)).set(["es-ES"], forKey: "AppleLanguages")
        #expect(try model().choice == .spanish)
    }
}
