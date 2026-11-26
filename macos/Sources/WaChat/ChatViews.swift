import AppKit
import QuickLook
import SwiftUI
import UniformTypeIdentifiers

let accent = Color(red: 0, green: 0.66, blue: 0.52)

// MARK: - Layout

struct MainView: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        @Bindable var model = model
        NavigationSplitView {
            ChatList()
                .navigationSplitViewColumnWidth(min: 260, ideal: 320, max: 420)
        } detail: {
            if model.selected != nil {
                ConversationView()
            } else {
                ContentUnavailableView("WaChat", systemImage: "bubble.left.and.bubble.right",
                                       description: Text("Select a chat to start messaging"))
            }
        }
        .searchable(text: $model.search, placement: .sidebar, prompt: "Search")
    }
}

// MARK: - Chat list

struct ChatList: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        @Bindable var model = model
        List(model.chats, id: \.jid, selection: $model.selected) { chat in
            ChatRow(chat: chat).tag(chat.jid)
        }
        .listStyle(.sidebar)
        .safeAreaInset(edge: .top) { StatusBanner() }
    }
}

struct StatusBanner: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        switch model.status {
        case .syncing:
            Label("Syncing chats…", systemImage: "arrow.triangle.2.circlepath")
                .font(.callout).foregroundStyle(.secondary).padding(.vertical, 4)
        case .disconnected(let message):
            Label(message, systemImage: "wifi.exclamationmark")
                .font(.callout).foregroundStyle(.orange).padding(.vertical, 4)
        default:
            EmptyView()
        }
    }
}

struct ChatRow: View {
    @Environment(AppModel.self) private var model
    let chat: ChatItem

    var body: some View {
        HStack(spacing: 10) {
            Avatar(jid: chat.jid, name: chat.name, path: chat.avatarPath, size: 42)
            VStack(alignment: .leading, spacing: 2) {
                HStack(alignment: .firstTextBaseline) {
                    Text(chat.name).font(.headline).lineLimit(1)
                    Spacer(minLength: 4)
                    Text(shortTime(chat.lastTs))
                        .font(.caption)
                        .foregroundStyle(chat.unread > 0 ? accent : .secondary)
                }
                HStack {
                    Text(chat.preview).font(.subheadline).foregroundStyle(.secondary).lineLimit(1)
                    Spacer(minLength: 4)
                    if chat.unread > 0 {
                        Text("\(min(chat.unread, 99))")
                            .font(.caption2.bold()).foregroundStyle(.white)
                            .padding(.horizontal, 6).padding(.vertical, 2)
                            .background(accent, in: .capsule)
                    }
                }
            }
        }
        .padding(.vertical, 4)
    }
}

struct Avatar: View {
    @Environment(AppModel.self) private var model
    let jid: String
    let name: String
    let path: String?
    let size: CGFloat

    var body: some View {
        Group {
            if let path, let image = ImageCache.shared.image(path) {
                Image(nsImage: image).resizable().scaledToFill()
            } else {
                ZStack {
                    Circle().fill(color.gradient)
                    Text(initials).font(.system(size: size * 0.38, weight: .semibold)).foregroundStyle(.white)
                }
            }
        }
        .frame(width: size, height: size)
        .clipShape(.circle)
        .onAppear { if path == nil { model.core.requestAvatar(jid: jid) } }
    }

    private var initials: String {
        let letters = name.split(separator: " ").compactMap { $0.first(where: { $0.isLetter || $0.isNumber }) }.prefix(2)
        return letters.isEmpty ? "?" : String(letters).uppercased()
    }

    private var color: Color {
        let hash = jid.unicodeScalars.reduce(7) { ($0 &* 31 &+ Int($1.value)) & 0xFFFFFF }
        return Color(hue: Double(hash % 360) / 360, saturation: 0.45, brightness: 0.7)
    }
}

// MARK: - Conversation

struct ConversationView: View {
    @Environment(AppModel.self) private var model
    @State private var deleting: MessageItem?
    @State private var preview: URL?
    @State private var dropTargeted = false

    var body: some View {
        ScrollViewReader { proxy in
            ScrollView {
                LazyVStack(spacing: 6) {
                    ForEach(Array(model.messages.enumerated()), id: \.element.id) { index, m in
                        if index == 0 || !sameDay(model.messages[index - 1].ts, m.ts) {
                            Text(dayLabel(m.ts))
                                .font(.caption.weight(.medium)).foregroundStyle(.secondary)
                                .padding(.horizontal, 10).padding(.vertical, 4)
                                .glassEffect(.regular, in: .capsule)
                                .padding(.vertical, 6)
                        }
                        MessageRow(message: m, isGroup: model.header?.isGroup ?? false, preview: $preview, deleting: $deleting)
                            .id(m.id)
                    }
                }
                .padding(.horizontal, 18)
                .padding(.vertical, 12)
            }
            .defaultScrollAnchor(.bottom)
            .onChange(of: model.messages.last?.id) { _, id in
                if let id { withAnimation(.snappy) { proxy.scrollTo(id, anchor: .bottom) } }
            }
            .onChange(of: model.selected) { _, _ in
                if let id = model.messages.last?.id { proxy.scrollTo(id, anchor: .bottom) }
            }
        }
        .safeAreaInset(edge: .bottom) { Composer() }
        .navigationTitle(model.header?.name ?? "")
        .navigationSubtitle(model.header?.subtitle ?? "")
        .toolbar {
            ToolbarItem(placement: .navigation) {
                if let h = model.header, let jid = model.selected {
                    Avatar(jid: jid, name: h.name, path: h.avatarPath, size: 30)
                }
            }
        }
        .quickLookPreview($preview)
        .onDrop(of: [.fileURL], isTargeted: $dropTargeted) { providers in
            for p in providers {
                _ = p.loadObject(ofClass: URL.self) { url, _ in
                    if let url { DispatchQueue.main.async { model.attachments.append(url) } }
                }
            }
            return true
        }
        .overlay {
            if dropTargeted {
                RoundedRectangle(cornerRadius: 16).stroke(accent, style: .init(lineWidth: 3, dash: [8]))
                    .padding(8).allowsHitTesting(false)
            }
        }
        .confirmationDialog("Delete message?", isPresented: Binding(get: { deleting != nil }, set: { if !$0 { deleting = nil } }),
                            presenting: deleting) { m in
            if m.canDeleteForEveryone {
                Button("Delete for everyone", role: .destructive) { model.core.deleteForEveryone(jid: model.selected ?? "", id: m.id) }
            }
            Button("Delete for me", role: .destructive) { model.core.deleteForMe(jid: model.selected ?? "", id: m.id) }
            Button("Cancel", role: .cancel) {}
        }
    }
}

struct MessageRow: View {
    @Environment(AppModel.self) private var model
    let message: MessageItem
    let isGroup: Bool
    @Binding var preview: URL?
    @Binding var deleting: MessageItem?

    var body: some View {
        HStack {
            if message.fromMe { Spacer(minLength: 80) }
            bubble
                .contextMenu { menu }
            if !message.fromMe { Spacer(minLength: 80) }
        }
    }

    private var isSticker: Bool { message.media?.kind == .sticker }

    private var bubble: some View {
        VStack(alignment: .leading, spacing: 4) {
            if isGroup, let name = message.senderName, !message.fromMe {
                Text(name).font(.caption.bold()).foregroundStyle(accent)
            }
            if let media = message.media, !message.deleted {
                MediaView(message: message, media: media, preview: $preview)
            }
            if message.deleted {
                Label(message.fromMe ? "You deleted this message" : "This message was deleted", systemImage: "nosign")
                    .italic().foregroundStyle(.secondary)
            } else if !message.text.isEmpty {
                Text(message.text).textSelection(.enabled)
            }
            HStack(spacing: 4) {
                Spacer(minLength: 0)
                if message.edited { Text("edited") }
                Text(clock(message.ts))
                if message.sending { Image(systemName: "clock") }
            }
            .font(.caption2).foregroundStyle(.secondary)
        }
        .padding(.horizontal, isSticker ? 0 : 10)
        .padding(.vertical, isSticker ? 0 : 7)
        .frame(maxWidth: 520, alignment: .leading)
        .background {
            if !isSticker {
                RoundedRectangle(cornerRadius: 16, style: .continuous)
                    .fill(message.fromMe ? AnyShapeStyle(accent.opacity(0.28)) : AnyShapeStyle(.background.secondary))
            }
        }
        .fixedSize(horizontal: false, vertical: true)
    }

    @ViewBuilder private var menu: some View {
        if !message.deleted && !message.text.isEmpty {
            Button("Copy", systemImage: "doc.on.doc") {
                NSPasteboard.general.clearContents()
                NSPasteboard.general.setString(message.text, forType: .string)
            }
        }
        if message.canEdit {
            Button("Edit", systemImage: "pencil") { model.startEdit(message) }
        }
        Divider()
        Button("Delete…", systemImage: "trash", role: .destructive) { deleting = message }
    }
}

struct MediaView: View {
    @Environment(AppModel.self) private var model
    let message: MessageItem
    let media: MediaItem
    @Binding var preview: URL?

    var body: some View {
        switch media.kind {
        case .image, .sticker:
            visual(showPlay: false)
                .onAppear { model.ensureDownloaded(message) }
                .onTapGesture {
                    if media.kind == .image { model.withMedia(message) { m in preview = m.media?.localPath.map(URL.init(fileURLWithPath:)) } }
                }
        case .video, .gif:
            visual(showPlay: true)
                .onTapGesture { model.withMedia(message) { m in preview = m.media?.localPath.map(URL.init(fileURLWithPath:)) } }
        case .voice, .audio:
            AudioRow(message: message, media: media)
        case .document:
            HStack(spacing: 10) {
                Image(systemName: "doc.fill").font(.system(size: 28)).foregroundStyle(accent)
                VStack(alignment: .leading) {
                    Text(media.fileName ?? "Document").lineLimit(1)
                    Text(sizeLabel(media.size)).font(.caption).foregroundStyle(.secondary)
                }
                Spacer(minLength: 12)
                if media.downloading {
                    ProgressView().controlSize(.small)
                } else {
                    Button(media.localPath == nil ? "Download" : "Open") {
                        model.withMedia(message) { m in if let p = m.media?.localPath { NSWorkspace.shared.open(URL(fileURLWithPath: p)) } }
                    }
                    .buttonStyle(.glass)
                }
            }
            .frame(minWidth: 240)
        }
    }

    private var size: CGSize {
        if media.kind == .sticker { return CGSize(width: 150, height: 150) }
        let w = CGFloat(max(media.width, 1)), h = CGFloat(max(media.height, 1))
        if media.width == 0 || media.height == 0 { return CGSize(width: 300, height: 220) }
        let scale = min(320 / w, 320 / h, 1)
        return CGSize(width: max(w * scale, 120), height: max(h * scale, 80))
    }

    @ViewBuilder private func visual(showPlay: Bool) -> some View {
        let path = (media.kind == .image || media.kind == .sticker) ? (media.localPath ?? media.thumbPath) : media.thumbPath
        ZStack {
            if let path, let image = ImageCache.shared.image(path) {
                Image(nsImage: image).resizable().scaledToFill()
            } else {
                Rectangle().fill(.quaternary)
            }
            if media.downloading {
                ProgressView().controlSize(.large)
                    .padding(10).glassEffect(.regular, in: .circle)
            } else if showPlay {
                Image(systemName: media.localPath == nil ? "arrow.down" : "play.fill")
                    .font(.title2).foregroundStyle(.white)
                    .frame(width: 52, height: 52)
                    .glassEffect(.regular.interactive(), in: .circle)
            } else if media.failed {
                Label("Tap to retry", systemImage: "exclamationmark.triangle").padding(8).glassEffect()
            }
        }
        .frame(width: size.width, height: size.height)
        .clipShape(.rect(cornerRadius: 12, style: .continuous))
        .overlay(alignment: .bottomLeading) {
            if showPlay {
                Text(duration(media.seconds)).font(.caption.monospacedDigit()).foregroundStyle(.white)
                    .padding(.horizontal, 8).padding(.vertical, 3)
                    .glassEffect(.regular, in: .capsule).padding(8)
            }
        }
        .contentShape(.rect)
    }
}

struct AudioRow: View {
    @Environment(AppModel.self) private var model
    let message: MessageItem
    let media: MediaItem

    var body: some View {
        let playing = model.playback.playingId == message.id
        HStack(spacing: 10) {
            Button {
                model.togglePlay(message)
            } label: {
                Group {
                    if media.downloading {
                        ProgressView().controlSize(.small)
                    } else {
                        Image(systemName: playing && !model.playback.paused ? "pause.fill" : "play.fill")
                    }
                }
                .frame(width: 34, height: 34)
            }
            .buttonStyle(.glass)
            .buttonBorderShape(.circle)
            VStack(alignment: .leading, spacing: 4) {
                ProgressView(value: playing && model.playback.duration > 0 ? min(model.playback.position / model.playback.duration, 1) : 0)
                    .tint(accent)
                HStack {
                    Image(systemName: media.kind == .voice ? "mic.fill" : "music.note")
                    Text(duration(playing ? UInt32(model.playback.position) : media.seconds)).monospacedDigit()
                    if media.failed { Text("· download failed").foregroundStyle(.orange) }
                }
                .font(.caption).foregroundStyle(.secondary)
            }
            .frame(width: 190)
        }
    }
}

// MARK: - Composer

struct Composer: View {
    @Environment(AppModel.self) private var model
    @FocusState private var focused: Bool

    var body: some View {
        @Bindable var model = model
        VStack(spacing: 8) {
            if let editing = model.editing {
                HStack {
                    Label("Editing message", systemImage: "pencil").foregroundStyle(accent).font(.callout.bold())
                    Text(editing.text).lineLimit(1).foregroundStyle(.secondary)
                    Spacer()
                    Button("Cancel", systemImage: "xmark") { model.cancelEdit() }
                        .labelStyle(.iconOnly).buttonStyle(.borderless).keyboardShortcut(.escape, modifiers: [])
                }
            }
            if !model.attachments.isEmpty {
                ScrollView(.horizontal) {
                    HStack {
                        ForEach(model.attachments, id: \.self) { url in
                            HStack(spacing: 6) {
                                Image(systemName: icon(for: url))
                                Text(url.lastPathComponent).lineLimit(1)
                                Button { model.attachments.removeAll { $0 == url } } label: { Image(systemName: "xmark.circle.fill") }
                                    .buttonStyle(.plain).foregroundStyle(.secondary)
                            }
                            .padding(.horizontal, 10).padding(.vertical, 6)
                            .glassEffect(.regular, in: .capsule)
                        }
                    }
                }
                .scrollIndicators(.never)
            }
            if model.recording.active {
                VoiceBar()
            } else {
                inputRow
            }
        }
        .padding(12)
        .glassEffect(.regular, in: .rect(cornerRadius: 24, style: .continuous))
        .padding(.horizontal, 16)
        .padding(.bottom, 12)
    }

    private var inputRow: some View {
        @Bindable var model = model
        let canSend = !model.draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || !model.attachments.isEmpty
        return HStack(alignment: .bottom, spacing: 10) {
            if model.editing == nil {
                Button("Attach", systemImage: "paperclip") { model.pickFiles() }
                    .labelStyle(.iconOnly)
                    .buttonStyle(.glass).buttonBorderShape(.circle).controlSize(.large)
                    .help("Attach photos, videos or files (or drop them on the chat)")
            }
            TextField(model.attachments.isEmpty ? "Message" : "Add a caption", text: $model.draft, axis: .vertical)
                .textFieldStyle(.plain)
                .lineLimit(1...6)
                .padding(.vertical, 8)
                .focused($focused)
                .onSubmit { model.send() }
            if canSend || model.editing != nil {
                Button("Send", systemImage: model.editing == nil ? "arrow.up" : "checkmark") { model.send() }
                    .labelStyle(.iconOnly)
                    .buttonStyle(.glassProminent).buttonBorderShape(.circle).controlSize(.large)
                    .tint(accent)
                    .keyboardShortcut(.return, modifiers: .command)
            } else {
                Button("Record voice note", systemImage: "mic.fill") { model.recordVoice() }
                    .labelStyle(.iconOnly)
                    .buttonStyle(.glass).buttonBorderShape(.circle).controlSize(.large)
            }
        }
        .onAppear { focused = true }
        .onChange(of: model.editing?.id) { _, _ in focused = true }
    }

    private func icon(for url: URL) -> String {
        guard let type = UTType(filenameExtension: url.pathExtension) else { return "doc" }
        if type.conforms(to: .image) { return "photo" }
        if type.conforms(to: .movie) { return "film" }
        if type.conforms(to: .audio) { return "waveform" }
        return "doc"
    }
}

struct VoiceBar: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        let r = model.recording
        let previewing = model.playback.playingId == "__voice_preview__"
        HStack(spacing: 12) {
            Button("Discard", systemImage: "trash") { model.discardVoice() }
                .labelStyle(.iconOnly).buttonStyle(.glass).buttonBorderShape(.circle).controlSize(.large)
                .tint(.red)
            if r.paused {
                Button(previewing && !model.playback.paused ? "Pause" : "Listen",
                       systemImage: previewing && !model.playback.paused ? "pause.fill" : "play.fill") {
                    model.core.voicePreviewToggle()
                }
                .labelStyle(.iconOnly).buttonStyle(.glass).buttonBorderShape(.circle).controlSize(.large)
                ProgressView(value: previewing && model.playback.duration > 0 ? min(model.playback.position / model.playback.duration, 1) : 0)
                    .tint(accent)
                Text(duration(UInt32(previewing ? model.playback.position : r.seconds))).monospacedDigit()
                Button("Continue recording", systemImage: "mic.fill") { model.recordVoice() }
                    .labelStyle(.iconOnly).buttonStyle(.glass).buttonBorderShape(.circle).controlSize(.large)
                    .tint(.red)
            } else {
                Image(systemName: "record.circle").foregroundStyle(.red).symbolEffect(.pulse)
                Text(duration(UInt32(r.seconds))).monospacedDigit()
                LevelMeter(level: Double(r.level))
                Button("Pause and listen", systemImage: "pause.fill") { model.pauseVoice() }
                    .labelStyle(.iconOnly).buttonStyle(.glass).buttonBorderShape(.circle).controlSize(.large)
                    .tint(.red)
            }
            Button("Send voice note", systemImage: "arrow.up") { model.sendVoice() }
                .labelStyle(.iconOnly).buttonStyle(.glassProminent).buttonBorderShape(.circle).controlSize(.large)
                .tint(accent)
        }
    }
}

struct LevelMeter: View {
    let level: Double

    var body: some View {
        GeometryReader { geo in
            Capsule().fill(.quaternary)
                .overlay(alignment: .leading) {
                    Capsule().fill(accent.gradient).frame(width: max(6, geo.size.width * level))
                        .animation(.linear(duration: 0.1), value: level)
                }
        }
        .frame(height: 6)
    }
}

// MARK: - Helpers

@MainActor
final class ImageCache {
    static let shared = ImageCache()
    private let cache = NSCache<NSString, NSImage>()

    init() { cache.countLimit = 300 }

    func image(_ path: String) -> NSImage? {
        if let hit = cache.object(forKey: path as NSString) { return hit }
        guard let img = NSImage(contentsOfFile: path) else { return nil }
        cache.setObject(img, forKey: path as NSString)
        return img
    }
}

private let clockFormatter: DateFormatter = {
    let f = DateFormatter()
    f.timeStyle = .short
    f.dateStyle = .none
    return f
}()

private let shortDateFormatter: DateFormatter = {
    let f = DateFormatter()
    f.dateStyle = .short
    f.timeStyle = .none
    return f
}()

func date(_ ts: Int64) -> Date { Date(timeIntervalSince1970: TimeInterval(ts)) }

func clock(_ ts: Int64) -> String { clockFormatter.string(from: date(ts)) }

func shortTime(_ ts: Int64) -> String {
    guard ts > 0 else { return "" }
    let d = date(ts)
    if Calendar.current.isDateInToday(d) { return clockFormatter.string(from: d) }
    if Calendar.current.isDateInYesterday(d) { return "Yesterday" }
    return shortDateFormatter.string(from: d)
}

func dayLabel(_ ts: Int64) -> String {
    let d = date(ts)
    if Calendar.current.isDateInToday(d) { return "Today" }
    if Calendar.current.isDateInYesterday(d) { return "Yesterday" }
    return d.formatted(date: .complete, time: .omitted)
}

func sameDay(_ a: Int64, _ b: Int64) -> Bool { Calendar.current.isDate(date(a), inSameDayAs: date(b)) }

func duration(_ secs: UInt32) -> String { String(format: "%d:%02d", secs / 60, secs % 60) }

func sizeLabel(_ bytes: UInt64) -> String {
    bytes == 0 ? "" : ByteCountFormatter.string(fromByteCount: Int64(bytes), countStyle: .file)
}
