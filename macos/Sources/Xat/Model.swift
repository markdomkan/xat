import AppKit
import Observation
import SwiftUI

/// Bridges Rust's "something changed" callback onto the main thread, coalescing bursts.
final class Listener: CoreListener, @unchecked Sendable {
    weak var model: AppModel?
    private var pending = false
    private let lock = NSLock()

    func onChange() {
        lock.lock()
        defer { lock.unlock() }
        guard !pending else { return }
        pending = true
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.03) { [weak self] in
            guard let self else { return }
            self.lock.lock()
            self.pending = false
            self.lock.unlock()
            self.model?.refresh()
        }
    }
}

@MainActor
@Observable
final class AppModel {
    let core: WaCore
    private let listener: Listener

    var status: CoreStatus = .starting
    var chats: [ChatItem] = []
    var search = "" { didSet { refreshChats() } }
    var selected: String? {
        didSet {
            guard selected != oldValue else { return }
            draft = ""
            editing = nil
            replyingTo = nil
            attachments = []
            if recording.active { core.voiceDiscard() }
            dismissedLink = nil
            draftLink = nil
            if let jid = selected { core.openChat(jid: jid) }
            refresh()
        }
    }
    var header: ChatHeader?
    var messages: [MessageItem] = []
    var playback = PlaybackState(playingId: nil, paused: false, position: 0, duration: 0)
    var recording = RecordingState(active: false, paused: false, seconds: 0, level: 0)
    var toast: String?

    /// Message to scroll to (tapping a quote) and the one briefly highlighted after the jump.
    var jumpTarget: String?
    var highlighted: String?

    // Composer
    var draft = "" { didSet { if draft != oldValue { draftChanged() } } }
    /// Preview card of the first link in the draft, sent with the message unless dismissed.
    var draftLink: DraftLink?
    /// Link whose card the user closed with ✕; it goes out as plain text.
    var dismissedLink: String?
    private var linkTask: Task<Void, Never>?
    var editing: MessageItem?
    /// The message the next text, file or voice note answers.
    var replyingTo: MessageItem?
    var attachments: [URL] = [] { didSet { if attachments != oldValue { updateDraftLink(fetch: false) } } }

    /// Media ids to open/play as soon as their download finishes.
    private var afterDownload: [String: (MessageItem) -> Void] = [:]
    private var recordingTimer: Timer?

    init() {
        listener = Listener()
        core = WaCore(listener: listener)
        listener.model = self
        refresh()
    }

    func refresh() {
        let wasConnected = status == .connected
        status = core.status()
        // The chat restored at launch was opened before the connection; open it again so the
        // core can do what needs the phone (e.g. fetching missing reply quotes).
        if !wasConnected, status == .connected, let jid = selected { core.openChat(jid: jid) }
        refreshChats()
        if let jid = selected {
            header = core.chatHeader(jid: jid)
            let fresh = core.messages(jid: jid)
            if fresh != messages { messages = fresh }
            // Viewing the chat: keep it marked as read.
            if chats.first(where: { $0.jid == jid })?.unread ?? 0 > 0 { core.openChat(jid: jid) }
            runAfterDownload()
        } else {
            header = nil
            messages = []
        }
        updateDraftLink(fetch: false)
        playback = core.playback()
        recording = core.voiceState()
        if let t = core.takeToast() { show(t) }
        // Unread total on the Dock icon, like Messages.
        let unread = chats.reduce(0) { $0 + Int($1.unread) }
        let badge = unread == 0 ? "" : unread > 99 ? "99+" : String(unread)
        if NSApp.dockTile.badgeLabel ?? "" != badge { NSApp.dockTile.badgeLabel = badge }
    }

    private func refreshChats() {
        let fresh = core.chats(query: search)
        if fresh != chats { chats = fresh }
    }

    func show(_ text: String) {
        toast = text
        Task { @MainActor in
            try? await Task.sleep(for: .seconds(4))
            if self.toast == text { self.toast = nil }
        }
    }

    /// Scroll to the quoted message and flash it, like WhatsApp does.
    func jump(to id: String) {
        guard messages.contains(where: { $0.id == id }) else {
            show("The original message isn't loaded")
            return
        }
        jumpTarget = id
        highlighted = id
        Task { @MainActor in
            try? await Task.sleep(for: .seconds(1.4))
            if self.highlighted == id { self.highlighted = nil }
        }
    }

    // MARK: Sending

    func send() {
        guard let jid = selected else { return }
        let text = draft.trimmingCharacters(in: .whitespacesAndNewlines)
        if let msg = editing {
            if !text.isEmpty, text != msg.text { core.editMessage(jid: jid, id: msg.id, text: text) }
            editing = nil
        } else if !attachments.isEmpty {
            core.sendFiles(jid: jid, paths: attachments.map(\.path), caption: text, replyTo: replyingTo?.id)
            attachments = []
            replyingTo = nil
        } else if !text.isEmpty {
            let link = core.composerLink(text: text, fetch: false)?.link
            let wantsPreview = dismissedLink == nil || link != dismissedLink
            core.sendText(jid: jid, text: text, replyTo: replyingTo?.id, linkPreview: wantsPreview)
            replyingTo = nil
        }
        draft = ""
        dismissedLink = nil
        draftLink = nil
    }

    // MARK: Link preview in the composer

    /// Build the preview after a short pause in typing, like WhatsApp, not on every key.
    private func draftChanged() {
        linkTask?.cancel()
        updateDraftLink(fetch: false)
        guard editing == nil, attachments.isEmpty, draftLink == nil || draftLink?.loading == true else { return }
        linkTask = Task { @MainActor in
            try? await Task.sleep(for: .milliseconds(600))
            guard !Task.isCancelled else { return }
            self.updateDraftLink(fetch: true)
        }
    }

    private func updateDraftLink(fetch: Bool) {
        var fresh: DraftLink?
        if editing == nil, attachments.isEmpty, selected != nil {
            fresh = core.composerLink(text: draft, fetch: fetch)
        }
        if let f = fresh, f.link == dismissedLink { fresh = nil }
        if fresh != draftLink { draftLink = fresh }
    }

    /// ✕ on the card: send this link without a preview.
    func dismissDraftLink() {
        dismissedLink = draftLink?.link
        draftLink = nil
    }

    func startEdit(_ m: MessageItem) {
        editing = m
        replyingTo = nil
        attachments = []
        draft = m.text
        draftLink = nil
    }

    /// Answer `m`: keeps whatever is already typed, like Messages and WhatsApp.
    func startReply(_ m: MessageItem) {
        if editing != nil { cancelEdit() }
        replyingTo = m
    }

    func cancelReply() {
        replyingTo = nil
    }

    /// Reply to the newest message that can be answered.
    func replyToLast() {
        if let m = messages.last(where: { !$0.deleted && !$0.sending }) { startReply(m) }
    }

    // MARK: Swipe to reply

    /// Message under the pointer, the one a trackpad swipe acts on.
    var hoveredMessage: String?
    /// Message being swiped and how far (points); past `swipeThreshold` it becomes a reply.
    var swipeId: String?
    var swipeOffset: CGFloat = 0
    let swipeThreshold: CGFloat = 60
    private var swipeCandidate: String?
    private var swipeTravel = CGSize.zero
    private var swipeDecided = false

    /// Two-finger swipe right on a message replies to it, like Messages and WhatsApp on iPhone.
    /// Returns true when the event was taken (a horizontal swipe on a message); others go on to the scroll view.
    func handleScroll(_ e: NSEvent) -> Bool {
        guard e.hasPreciseScrollingDeltas, e.momentumPhase.isEmpty else { return swipeId != nil }
        switch e.phase {
        case .began:
            swipeCandidate = hoveredMessage
            swipeTravel = .zero
            swipeDecided = false
            return false
        case .changed:
            if !swipeDecided {
                swipeTravel.width += e.scrollingDeltaX
                swipeTravel.height += e.scrollingDeltaY
                guard abs(swipeTravel.width) + abs(swipeTravel.height) > 6 else { return false }
                swipeDecided = true
                if swipeTravel.width > 0, abs(swipeTravel.width) > abs(swipeTravel.height) * 1.5,
                    let id = swipeCandidate, messages.contains(where: { $0.id == id && !$0.deleted && !$0.sending })
                {
                    swipeId = id
                    swipeOffset = swipeTravel.width
                }
            } else if swipeId != nil {
                let before = swipeOffset
                // Rubber band past the threshold.
                let step = swipeOffset > swipeThreshold ? e.scrollingDeltaX * 0.3 : e.scrollingDeltaX
                swipeOffset = min(max(0, swipeOffset + step), swipeThreshold + 30)
                if (before < swipeThreshold) != (swipeOffset < swipeThreshold) {
                    NSHapticFeedbackManager.defaultPerformer.perform(.alignment, performanceTime: .now)
                }
            }
            return swipeId != nil
        case .ended, .cancelled:
            guard let id = swipeId else { return false }
            if e.phase == .ended, swipeOffset >= swipeThreshold, let m = messages.first(where: { $0.id == id }) {
                startReply(m)
            }
            withAnimation(.snappy) { swipeOffset = 0 }
            swipeId = nil
            return true
        default:
            return swipeId != nil
        }
    }

    func cancelEdit() {
        editing = nil
        draft = ""
    }

    func pickFiles() {
        let panel = NSOpenPanel()
        panel.allowsMultipleSelection = true
        panel.canChooseDirectories = false
        panel.message = "Choose photos, videos or files to send"
        if panel.runModal() == .OK { attachments += panel.urls }
    }

    // MARK: Media

    /// Download if needed, then run `action` with the updated message.
    func withMedia(_ m: MessageItem, _ action: @escaping (MessageItem) -> Void) {
        guard let jid = selected, let media = m.media else { return }
        if media.localPath != nil {
            action(m)
        } else if !media.downloading {
            afterDownload[m.id] = action
            core.download(jid: jid, id: m.id)
        }
    }

    func ensureDownloaded(_ m: MessageItem) {
        guard let jid = selected, let media = m.media, media.localPath == nil, !media.downloading, !media.failed else {
            return
        }
        core.download(jid: jid, id: m.id)
    }

    private func runAfterDownload() {
        guard !afterDownload.isEmpty else { return }
        for m in messages where afterDownload[m.id] != nil {
            if m.media?.localPath != nil {
                afterDownload.removeValue(forKey: m.id)?(m)
            } else if m.media?.failed == true {
                afterDownload.removeValue(forKey: m.id)
            }
        }
    }

    func togglePlay(_ m: MessageItem) {
        if playback.playingId == m.id {
            core.togglePause()
        } else {
            withMedia(m) { [core] m in
                if let p = m.media?.localPath { core.play(id: m.id, path: p) }
            }
        }
    }

    /// Seek within a message; starts it first if another one (or none) is playing.
    func seek(_ m: MessageItem, to fraction: Double) {
        if playback.playingId == m.id {
            core.seek(fraction: fraction)
            if playback.paused { core.togglePause() }
        } else {
            withMedia(m) { [core] m in
                guard let p = m.media?.localPath else { return }
                core.play(id: m.id, path: p)
                core.seek(fraction: fraction)
            }
        }
    }

    // MARK: Voice notes

    /// Mic levels sampled every 0.1 s while recording, drawn as the live waveform.
    var recordLevels: [Float] = []

    func recordVoice() {
        if !recording.active { recordLevels = [] }
        if let err = core.voiceRecord() { show(err) }
        startRecordingTimer()
        refresh()
    }

    func pauseVoice() {
        if let err = core.voicePause() { show(err) }
        refresh()
    }

    func discardVoice() {
        recordLevels = []
        core.voiceDiscard()
        refresh()
    }

    func sendVoice() {
        guard let jid = selected else { return }
        if let err = core.voiceSend(jid: jid, replyTo: replyingTo?.id) { show(err) } else { replyingTo = nil }
        recordLevels = []
        refresh()
    }

    /// The mic level and timer aren't pushed from Rust, so poll while a note is open.
    private func startRecordingTimer() {
        recordingTimer?.invalidate()
        recordingTimer = Timer.scheduledTimer(withTimeInterval: 0.1, repeats: true) { [weak self] timer in
            MainActor.assumeIsolated {
                guard let self else { return timer.invalidate() }
                self.recording = self.core.voiceState()
                if self.recording.active && !self.recording.paused { self.recordLevels.append(self.recording.level) }
                if !self.recording.active { timer.invalidate() }
            }
        }
    }
}
