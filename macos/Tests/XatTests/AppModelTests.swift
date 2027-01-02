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

    @Test func theBadgeCountsUnreadChatsUpTo99() {
        #expect(model().chatList.badge.isEmpty)
        core.chatList = [chat("a", unread: 40), chat("b", unread: 2)]
        #expect(model().chatList.badge == "2")
        core.chatList = (1...100).map { chat("\($0)", unread: 1) }
        #expect(model().chatList.badge == "99+")
    }

    private final class FakeNotifier: Notifier {
        var changes: [NotificationChanges] = []
        func apply(_ new: NotificationChanges) { changes.append(new) }
    }

    @Test func notificationsAreShownOnce() {
        let notifier = FakeNotifier()
        let model = AppModel(core: core, notifier: notifier) { _ in }
        let item = NotificationItem(chat: ana, id: "a", chatName: "Ana", sender: nil, text: "hi")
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
        model.chatList.search = "ber"
        #expect(model.chatList.chats.map(\.id) == ["Berta"])
    }

    @Test func aChatStartsWithWhoeverTheSearchNames() {
        let joan = NewChat(id: "other/joan", title: "New chat with joan", channelName: "Other")
        core.newChatList = [joan]
        let model = model()
        #expect(model.chatList.newChats.isEmpty)
        model.chatList.search = "joan"
        #expect(model.chatList.newChats == [joan])
        model.start(joan)
        #expect(model.selected == joan.id && model.chatList.search.isEmpty && model.chatList.newChats.isEmpty)
    }

    @Test func someoneNewIsNamedInTheSearchOfEveryChannel() {
        core.filters = [nil, "channel", "other"].map {
            ChannelFilter(channel: $0, name: "", color: nil, unreadChats: 0)
        }
        let model = model()
        #expect(!model.chatList.canStartChats)
        core.newChatList = [NewChat(id: "other/joan", title: "", channelName: "")]
        model.refresh()
        #expect(model.chatList.canStartChats)
        model.chatList.channel = "channel"
        model.chatList.search = "ana"
        model.chatList.nameSomeone()
        #expect(model.chatList.isNamingSomeone && model.chatList.search.isEmpty && model.chatList.channel == nil)
    }

    @Test func aChannelFiltersTheChatsUntilItsAccountGoes() {
        let filter = { (id: String?) in ChannelFilter(channel: id, name: id ?? "", color: nil, unreadChats: 0) }
        core.filters = [filter(nil), filter("channel"), filter("other")]
        core.chatList = [chat("Ana", unread: 1), chat("Berta", unread: 2)]
        core.chatChannels = ["Berta": "other"]
        let model = model()
        model.chatList.channel = "other"
        #expect(model.chatList.chats.map(\.id) == ["Berta"] && model.chatList.badge == "3")
        core.filters = []
        model.refresh()
        #expect(model.chatList.channel == nil && model.chatList.chats.count == 2)
    }

    @Test func theOpenChatStaysReadThoughItIsFilteredOut() {
        core.chatList = [chat(ana)]
        let model = model()
        model.selected = ana
        model.chatList.search = "berta"
        core.calls = []
        core.chatList = [chat(ana, unread: 1)]
        model.refresh()
        #expect(core.calls == ["open \(ana)"])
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
        core.accountList = [account("channel", .syncing)]
        let model = model()
        model.selected = ana
        core.calls = []
        core.accountList = [account("channel", .connected)]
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
        #expect(model.files.preview?.path == "/b.jpg")
    }

    @Test func jumpingToAMissingMessageExplainsIt() {
        core.messageList = [message("a")]
        let model = model()
        model.selected = ana
        model.conversation.jump(to: "old")
        #expect(model.toast.text != nil && model.conversation.jumpTarget == nil)
        model.conversation.jump(to: "a")
        #expect(model.conversation.jumpTarget == "a" && model.conversation.highlighted == "a")
    }

    @Test func repliesToTheLastMessageThatCanBeAnswered() {
        core.messageList = [message("a"), message("b") { $0.deleted = true }, message("c") { $0.sending = true }]
        let model = model()
        model.selected = ana
        model.conversation.replyToLast()
        #expect(model.composer.replyingTo?.id == "a")
    }

    @Test func onlyAttachesWhereTheChatTakesFiles() {
        let model = model()
        #expect(!model.conversation.canAttach)
        model.selected = ana
        #expect(model.conversation.canAttach)
        core.canAttach = false
        model.refresh()
        #expect(!model.conversation.canAttach)
    }

    @Test func aReactionGoesToItsMessage() {
        let reaction = ReactionItem(emoji: "👍", mine: true, names: ["You"])
        core.messageList = [message("a") { $0.reactions = [reaction] }]
        let model = model()
        model.conversation.react(to: core.messageList[0], with: "👍")
        #expect(core.calls.isEmpty)
        model.selected = ana
        core.calls = []
        model.conversation.react(to: model.conversation.messages[0], with: "🙏")
        #expect(core.calls == ["react a 🙏"])
        #expect(model.conversation.messages[0].isMyReaction("👍") && !model.conversation.messages[0].isMyReaction("🙏"))
    }

    @Test func theReplyIsKeptIfTheVoiceNoteIsNotSent() {
        core.messageList = [message("a")]
        let model = model()
        model.selected = ana
        model.conversation.replyToLast()
        core.voiceError = "Recording too short"
        model.sendVoice()
        #expect(model.composer.replyingTo?.id == "a" && model.toast.text == "Recording too short")
        core.voiceError = nil
        model.sendVoice()
        #expect(model.composer.replyingTo == nil)
    }

    @Test func changingChatDiscardsTheVoiceNote() {
        let model = model()
        model.selected = ana
        model.voice.record()
        #expect(model.voice.recording.active)
        model.selected = "other"
        #expect(!model.voice.recording.active && core.calls.contains("discard voice"))
    }

    @Test func aNewCodeForgetsTheLastAccount() {
        let core = FakeCore()
        core.chatList = [chat(ana)]
        let model = AppModel(core: core) { _ in }
        model.selected = ana
        model.chatList.search = "ana"
        model.composer.draft = "hi"

        core.accountList = [account("channel", .linking(step: .scan(code: "code", expiresAt: 0)))]
        core.chatList = []
        model.refresh()

        #expect(model.selected == nil && model.chatList.search.isEmpty && model.composer.draft.isEmpty)
        #expect(model.accounts.linked.isEmpty)
    }

    @Test func onlyTheChatOfTheAccountThatGoesIsClosed() {
        core.accountList = [account("channel"), account("other")]
        core.chatChannels = ["berta": "other"]
        let model = model()
        core.accountList = [account("channel"), account("other", .unlinking)]
        model.selected = ana
        model.refresh()
        #expect(model.selected == ana)
        model.selected = "berta"
        model.refresh()
        #expect(model.selected == nil)
    }

    @Test func onlyTheAudioThatPlaysMoves() {
        core.playing = PlaybackState(playingId: "a", paused: false, position: 5, duration: 20)
        let player = model().player
        #expect(player.isCurrent(message("a")) && !player.isCurrent(message("b")))
        #expect(player.progress == 0.25)
    }
}
