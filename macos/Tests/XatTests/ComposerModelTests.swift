import Foundation
import Testing
import XatCore

@testable import Xat

@MainActor
struct ComposerModelTests {
    private let core = FakeCore()
    private let openChat = OpenChat()
    private let composer: ComposerModel

    init() {
        openChat.id = ana
        composer = ComposerModel(core: core, openChat: openChat)
    }

    @Test func sendsTheTextTrimmedAndStartsOver() {
        composer.startReply(to: message("a"))
        composer.draft = "  hello\n"
        composer.send()
        #expect(core.calls == ["text hello to \(ana), reply a, preview true"])
        #expect(composer.draft.isEmpty && composer.replyingTo == nil)
    }

    @Test func sendsNothingWithoutText() {
        composer.draft = "  "
        #expect(!composer.canSend)
        composer.send()
        #expect(core.calls.isEmpty)
    }

    @Test func theTextIsTheCaptionOfTheFiles() {
        composer.attachments = [URL(fileURLWithPath: "/a.jpg"), URL(fileURLWithPath: "/b.jpg")]
        composer.draft = "look"
        composer.send()
        #expect(core.calls == ["files /a.jpg /b.jpg caption look, reply -"])
        #expect(composer.attachments.isEmpty)
    }

    @Test func anEditIsSentOnlyIfTheTextChanged() {
        composer.startEdit(of: message("a", "one"))
        #expect(composer.draft == "one")
        composer.send()
        #expect(core.calls.isEmpty && composer.editing == nil)

        composer.startEdit(of: message("a", "one"))
        composer.draft = "two"
        composer.send()
        #expect(core.calls == ["edit a two"])
    }

    @Test func aReplyKeepsTheDraftButAnEditDoesNot() {
        composer.draft = "typed"
        composer.startReply(to: message("a"))
        #expect(composer.draft == "typed")

        composer.startEdit(of: message("b", "old"))
        #expect(composer.replyingTo == nil)
        composer.startReply(to: message("a"))
        #expect(composer.draft.isEmpty && composer.editing == nil)
    }

    @Test func aDismissedLinkIsSentWithoutPreview() {
        core.link = DraftLink(link: "xat.example", loading: false, preview: nil)
        composer.draft = "see xat.example"
        #expect(composer.link.card != nil)
        composer.link.dismiss()
        composer.refresh()
        #expect(composer.link.card == nil)
        composer.send()
        #expect(core.calls == ["text see xat.example to \(ana), reply -, preview false"])
    }

    private func person(_ name: String) -> MentionCandidate {
        MentionCandidate(id: "id-\(name)", name: name, number: "", color: 0, avatarPath: nil, avatarId: name)
    }

    @Test func pickingSomeoneWritesTheirNameWhereTheCursorIs() {
        core.people = [person("Ana"), person("Berta")]
        composer.draft = "🙂 @ tail"
        composer.cursor = 4
        #expect(composer.mentions.suggestions?.people.count == 2)
        composer.mentions.moveSelection(by: -1)
        composer.mention()
        #expect(composer.draft == "🙂 @Berta  tail")
        #expect(composer.cursorMove == 10)
        #expect(composer.mentions.suggestions == nil)
        composer.send()
        #expect(core.calls == ["text 🙂 @Berta  tail to \(ana), reply -, preview true @id-Berta"])
    }

    @Test func aClosedListStaysClosedForThatAt() {
        core.people = [person("Ana")]
        composer.draft = "@"
        composer.mentions.dismiss()
        composer.draft = "@A"
        #expect(composer.mentions.suggestions == nil)
        composer.draft = "@A @"
        #expect(composer.mentions.suggestions != nil)
    }

    @Test func startingOverLeavesNothing() {
        composer.draft = "typed"
        composer.startReply(to: message("a"))
        composer.startOver()
        #expect(composer.draft.isEmpty && composer.replyingTo == nil)
    }
}
