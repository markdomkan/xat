import Testing

@testable import Xat
@testable import XatCore

@MainActor
struct AccountsModelTests {
    private let core = FakeCore()

    private func model(_ accounts: AccountItem...) -> AccountsModel {
        core.accountList = accounts
        let model = AccountsModel(core: core)
        _ = model.refresh()
        return model
    }

    @Test func eachStatusShowsItsScreen() {
        let linking = [
            account("a", .linking(step: .wait)), account("a", .linking(step: .scan(code: "code", expiresAt: 0))),
            account("a", .linking(step: .startAgain)),
            account("a", .linking(step: .fill(fields: [], error: nil, isSending: false))),
        ]
        for chosen in linking { #expect(model(chosen).screen == .linking(chosen)) }
        for status in [CoreStatus.syncing, .connected, .disconnected(message: "offline")] {
            #expect(model(account("a", status)).screen == .chats)
        }
        for status in [CoreStatus.unlinked(byService: false), .unlinked(byService: true), .unlinking] {
            #expect(model(account("a", status)).screen == .choosing)
        }
        #expect(model(account("a", .starting)).screen == .starting)
    }

    @Test func oneLinkedAccountIsEnoughForTheChats() {
        let linking = account("a", .linking(step: .scan(code: "code", expiresAt: 0)))
        let unlinked = account("b", .unlinked(byService: false))
        #expect(model(linking, unlinked).screen == .linking(linking))
        #expect(model(linking, account("b")).screen == .chats)
        #expect(model(account("a", .starting), unlinked).screen == .starting)
    }

    @Test func tellsWhenAnAccountConnects() {
        let model = model(account("a"), account("b", .syncing))
        #expect(!model.refresh())
        core.accountList = [account("a"), account("b")]
        #expect(model.refresh())
        #expect(!model.refresh())
    }

    @Test func theCoreIsToldTheChannel() {
        let chosen = account("a")
        let model = model(chosen)
        model.link(chosen)
        model.submitLogin(chosen, answers: ["ana", "secret"])
        model.cancelLinking(chosen)
        model.logOut(chosen)
        #expect(core.calls == ["link a", "submit ana, secret to a", "cancel linking a", "log out of a"])
    }

    @Test func anotherAccountIsLinkedWithoutLeavingTheChats() {
        let linking = account("b", .linking(step: .scan(code: "code", expiresAt: 0)))
        #expect(model(account("a"), linking).isLinkingAnother)
        #expect(!model(account("a", .unlinked(byService: false)), linking).isLinkingAnother)
        #expect(!model(account("a"), account("b")).isLinkingAnother)
    }
}
