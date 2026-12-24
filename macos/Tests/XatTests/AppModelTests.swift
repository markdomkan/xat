import Foundation
import Testing

@testable import Xat
@testable import XatCore

@MainActor
struct AppModelTests {
    private let core = FakeCore()
    private let opened = Opened()

    private final class Opened {
        var urls: [URL] = []
    }

    private func model() -> AppModel {
        AppModel(core: core) { [opened] in opened.urls.append($0) }
    }

    @Test func theBadgeCountsUnreadMessagesUpTo99() {
        #expect(model().badge.isEmpty)
        core.chatList = [chat("a", unread: 40), chat("b", unread: 2)]
        #expect(model().badge == "42")
        core.chatList = [chat("a", unread: 60), chat("b", unread: 60)]
        #expect(model().badge == "99+")
    }

    private final class FakeNotifier: Notifier {
        var changes: [NotificationChanges] = []
        func apply(_ new: NotificationChanges) { changes.append(new) }
    }

    @Test func notificationsAreShownOnce() {
        let notifier = FakeNotifier()
        let model = AppModel(core: core, notifier: notifier) { _ in }
        let item = NotificationItem(jid: ana, id: "a", chatName: "Ana", sender: nil, text: "hi")
        core.notifications = NotificationChanges(remove: ["other"], show: [item])
        notifier.changes = []
        model.refresh()
        model.refresh()
        #expect(notifier.changes.map(\.show) == [[item], []])
        #expect(notifier.changes.map(\.remove) == [["other"], []])
    }

    @Test func searchingFiltersTheChats() {
        core.chatList = [chat("Ana"), chat("Berta")]
        let model = model()
        model.search = "ber"
        #expect(model.chats.map(\.jid) == ["Berta"])
    }

    @Test func theOpenChatStaysReadWhenMessagesArrive() {
        let model = model()
        model.selected = ana
        core.calls = []
        core.chatList = [chat(ana, unread: 1)]
        model.refresh()
        #expect(core.calls == ["open \(ana)"])
    }

    @Test func theChatIsOpenedAgainAfterConnecting() {
        core.currentStatus = .syncing
        let model = model()
        model.selected = ana
        core.calls = []
        core.currentStatus = .connected
        model.refresh()
        model.refresh()
        #expect(core.calls == ["open \(ana)"])
    }

    @Test func documentsOpenInTheirAppAndPhotosInQuickLook() {
        let model = model()
        model.selected = ana
        core.files = [FileItem(path: "/a.pdf", kind: .document), FileItem(path: "/b.jpg", kind: .image)]
        model.refresh()
        #expect(opened.urls.map(\.path) == ["/a.pdf"])
        #expect(model.preview?.path == "/b.jpg")
    }

    @Test func jumpingToAMissingMessageExplainsIt() {
        core.messageList = [message("a")]
        let model = model()
        model.selected = ana
        model.jump(to: "old")
        #expect(model.toast != nil && model.jumpTarget == nil)
        model.jump(to: "a")
        #expect(model.jumpTarget == "a" && model.highlighted == "a")
    }

    @Test func repliesToTheLastMessageThatCanBeAnswered() {
        core.messageList = [message("a"), message("b", deleted: true), message("c", sending: true)]
        let model = model()
        model.selected = ana
        model.replyToLast()
        #expect(model.composer.replyingTo?.id == "a")
    }

    @Test func onlyAttachesWhereTheChatTakesFiles() {
        let model = model()
        #expect(!model.canAttach)
        model.selected = ana
        #expect(model.canAttach)
        core.canAttach = false
        model.refresh()
        #expect(!model.canAttach)
    }

    @Test func aReactionGoesToItsMessage() {
        let reaction = ReactionItem(emoji: "👍", mine: true, names: ["You"])
        core.messageList = [message("a", reactions: [reaction])]
        let model = model()
        model.react(to: core.messageList[0], with: "👍")
        #expect(core.calls.isEmpty)
        model.selected = ana
        core.calls = []
        model.react(to: model.messages[0], with: "🙏")
        #expect(core.calls == ["react a 🙏"])
        #expect(model.messages[0].isMyReaction("👍") && !model.messages[0].isMyReaction("🙏"))
    }

    @Test func theReplyIsKeptIfTheVoiceNoteIsNotSent() {
        core.messageList = [message("a")]
        let model = model()
        model.selected = ana
        model.replyToLast()
        core.voiceError = "Recording too short"
        model.sendVoice()
        #expect(model.composer.replyingTo?.id == "a" && model.toast == "Recording too short")
        core.voiceError = nil
        model.sendVoice()
        #expect(model.composer.replyingTo == nil)
    }

    @Test func changingChatDiscardsTheVoiceNote() {
        let model = model()
        model.selected = ana
        model.recordVoice()
        #expect(model.voice.recording.active)
        model.selected = "other"
        #expect(!model.voice.recording.active && core.calls.contains("discard voice"))
    }

    @Test func aNewCodeForgetsTheLastAccount() {
        let core = FakeCore()
        core.chatList = [chat(ana)]
        let model = AppModel(core: core) { _ in }
        model.selected = ana
        model.search = "ana"
        model.composer.draft = "hi"

        core.currentStatus = .qr(code: "code", expiresAt: 0)
        core.chatList = []
        model.refresh()

        #expect(model.selected == nil && model.search.isEmpty && model.composer.draft.isEmpty)
        #expect(!model.canLogOut)
    }

    @Test func logsOutWarningWhenThePhoneCannotBeTold() {
        let core = FakeCore()
        let model = AppModel(core: core) { _ in }
        #expect(model.canLogOut && !model.logOutWarning.contains(t(.logOutOffline)))

        core.currentStatus = .disconnected(message: "Reconnecting…")
        model.refresh()
        #expect(model.canLogOut && model.logOutWarning.contains(t(.logOutOffline)))
        model.logOut()
        #expect(core.calls.contains("log out of whatsapp") && model.version == "1.2.3")
    }
}
