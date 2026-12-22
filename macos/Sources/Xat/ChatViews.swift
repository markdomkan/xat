import AppKit
import QuickLook
import SwiftUI
import UniformTypeIdentifiers

// Messages layout with WhatsApp-style greens, so it never looks like Messages itself.
// Outgoing bubbles use a deep emerald (#0B6B4F) so white text stays readable;
// accents (badges, icons, send button) use a brighter green (#25B074) so they stand out.
let accent = Color(red: 0.145, green: 0.690, blue: 0.455)
// Keep outgoingBubble in sync with Assets.xcassets/AccentColor, which colors the selected chat.
let outgoingBubble = Color(red: 0.043, green: 0.420, blue: 0.310)
let incomingBubble = Color(
    nsColor: NSColor(name: nil) { appearance in
        appearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
            ? NSColor(srgbRed: 0.165, green: 0.173, blue: 0.184, alpha: 1)
            : NSColor(srgbRed: 0.831, green: 0.843, blue: 0.863, alpha: 1)
    })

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
                ContentUnavailableView(
                    "No Conversation Selected", systemImage: "message",
                    description: Text("Choose a chat from the sidebar."))
            }
        }
        .searchable(text: $model.search, placement: .sidebar, prompt: "Search")
        .tint(accent)
    }
}

// MARK: - Chat list

struct ChatList: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        @Bindable var model = model
        List(model.chats, id: \.jid, selection: $model.selected) { chat in
            ChatRow(chat: chat, selected: model.selected == chat.jid).tag(chat.jid)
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
    let chat: ChatItem
    let selected: Bool

    var body: some View {
        HStack(alignment: .center, spacing: 8) {
            Circle()
                .fill(chat.unread > 0 ? (selected ? Color.white : accent) : .clear)
                .frame(width: 9, height: 9)
            Avatar(jid: chat.jid, name: chat.name, path: chat.avatarPath, size: 40)
            VStack(alignment: .leading, spacing: 1) {
                HStack(alignment: .firstTextBaseline) {
                    Text(chat.name).font(.body.weight(.semibold)).lineLimit(1)
                    Spacer(minLength: 4)
                    Text(shortTime(chat.lastTs))
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                }
                Text(chat.preview.isEmpty ? " " : chat.preview)
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                    .lineLimit(2, reservesSpace: true)
            }
        }
        .padding(.vertical, 5)
    }
}

struct Avatar: View {
    @Environment(AppModel.self) private var model
    let jid: String
    let name: String
    let path: String?
    let size: CGFloat
    var fetch = true

    var body: some View {
        Group {
            if let path, let image = ImageCache.shared.image(path) {
                Image(nsImage: image).resizable().scaledToFill()
            } else {
                // Messages-style monogram: gray gradient with white initials or a person glyph.
                ZStack {
                    Circle().fill(
                        LinearGradient(
                            colors: [Color(white: 0.66), Color(white: 0.52)], startPoint: .top, endPoint: .bottom))
                    if initials.isEmpty {
                        Image(systemName: jid.hasSuffix("@g.us") ? "person.2.fill" : "person.fill")
                            .font(.system(size: size * 0.45)).foregroundStyle(.white)
                    } else {
                        Text(initials).font(.system(size: size * 0.4, weight: .medium, design: .rounded))
                            .foregroundStyle(.white)
                    }
                }
            }
        }
        .frame(width: size, height: size)
        .clipShape(.circle)
        .onAppear { if fetch && path == nil { model.core.requestAvatar(jid: jid) } }
    }

    private var initials: String {
        let words = name.split(separator: " ")
        guard words.first?.first?.isLetter == true else { return "" }
        return String(words.prefix(2).compactMap(\.first)).uppercased()
    }
}

// MARK: - Conversation

/// Where a message sits inside a run of consecutive messages from the same sender.
struct Grouping {
    var timestamp: Bool
    var first: Bool
    var last: Bool
}

private let groupGap: Int64 = 30 * 60

func grouping(_ msgs: [MessageItem], _ i: Int) -> Grouping {
    let m = msgs[i]
    func breaks(_ a: MessageItem, _ b: MessageItem) -> Bool { b.ts - a.ts > groupGap || !sameDay(a.ts, b.ts) }
    func sameSender(_ a: MessageItem, _ b: MessageItem) -> Bool {
        a.fromMe == b.fromMe && a.senderName == b.senderName && !a.deleted && !b.deleted
    }
    let prev = i > 0 ? msgs[i - 1] : nil
    let next = i + 1 < msgs.count ? msgs[i + 1] : nil
    let timestamp = prev.map { breaks($0, m) } ?? true
    let first = timestamp || prev.map { !sameSender($0, m) } ?? true
    let last = next.map { breaks(m, $0) || !sameSender(m, $0) } ?? true
    return Grouping(timestamp: timestamp, first: first, last: last)
}

struct ConversationView: View {
    @Environment(AppModel.self) private var model
    @State private var deleting: MessageItem?
    @State private var preview: URL?
    @State private var dropTargeted = false
    @State private var scrollMonitor: Any?

    var body: some View {
        let msgs = model.messages
        let isGroup = model.header?.isGroup ?? false
        ScrollViewReader { proxy in
            ScrollView {
                LazyVStack(spacing: 0) {
                    ForEach(Array(msgs.enumerated()), id: \.element.id) { index, m in
                        let g = grouping(msgs, index)
                        if g.timestamp {
                            TimestampLabel(ts: m.ts).padding(.top, index == 0 ? 4 : 14).padding(.bottom, 6)
                        }
                        MessageRow(message: m, isGroup: isGroup, grouping: g, preview: $preview, deleting: $deleting)
                            .padding(.top, g.first && !g.timestamp ? 8 : 2)
                            .id(m.id)
                    }
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 12)
            }
            .defaultScrollAnchor(.bottom)
            .onChange(of: msgs.last?.id) { _, id in
                if let id { withAnimation(.snappy) { proxy.scrollTo(id, anchor: .bottom) } }
            }
            .onChange(of: model.selected) { _, _ in
                if let id = model.messages.last?.id { proxy.scrollTo(id, anchor: .bottom) }
            }
            .onChange(of: model.jumpTarget) { _, id in
                guard let id else { return }
                withAnimation(.snappy) { proxy.scrollTo(id, anchor: .center) }
                model.jumpTarget = nil
            }
        }
        .onAppear {
            scrollMonitor = NSEvent.addLocalMonitorForEvents(matching: .scrollWheel) { [model] e in
                nonisolated(unsafe) let event = e
                let taken = MainActor.assumeIsolated { model.handleScroll(event) }
                return taken ? nil : e
            }
        }
        .onDisappear {
            if let scrollMonitor { NSEvent.removeMonitor(scrollMonitor) }
            scrollMonitor = nil
        }
        .safeAreaInset(edge: .bottom) { Composer() }
        .navigationTitle(model.header?.name ?? "")
        .toolbar(removing: .title)
        .toolbar {
            ToolbarItem(placement: .principal) {
                if let h = model.header, let jid = model.selected {
                    HStack(spacing: 8) {
                        Avatar(jid: jid, name: h.name, path: h.avatarPath, size: 26)
                        VStack(alignment: .leading, spacing: 0) {
                            Text(h.name).font(.headline).lineLimit(1)
                            if !h.subtitle.isEmpty {
                                Text(h.subtitle).font(.caption).foregroundStyle(.secondary).lineLimit(1)
                            }
                        }
                    }
                    .padding(.horizontal, 6)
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
        .confirmationDialog(
            "Delete message?", isPresented: Binding(get: { deleting != nil }, set: { if !$0 { deleting = nil } }),
            presenting: deleting
        ) { m in
            if m.canDeleteForEveryone {
                Button("Delete for Everyone", role: .destructive) {
                    model.core.deleteForEveryone(jid: model.selected ?? "", id: m.id)
                }
            }
            Button("Delete for Me", role: .destructive) { model.core.deleteForMe(jid: model.selected ?? "", id: m.id) }
            Button("Cancel", role: .cancel) {}
        }
    }
}

struct TimestampLabel: View {
    let ts: Int64

    var body: some View {
        (Text(dayPart).fontWeight(.semibold) + Text(" ") + Text(clock(ts)))
            .font(.caption)
            .foregroundStyle(.secondary)
            .frame(maxWidth: .infinity)
    }

    private var dayPart: String {
        let d = date(ts)
        let cal = Calendar.current
        if cal.isDateInToday(d) { return "Today" }
        if cal.isDateInYesterday(d) { return "Yesterday" }
        if let days = cal.dateComponents([.day], from: cal.startOfDay(for: d), to: cal.startOfDay(for: .now)).day,
            days < 7
        {
            return d.formatted(.dateTime.weekday(.wide))
        }
        return d.formatted(date: .abbreviated, time: .omitted)
    }
}

struct MessageRow: View {
    @Environment(AppModel.self) private var model
    let message: MessageItem
    let isGroup: Bool
    let grouping: Grouping
    @Binding var preview: URL?
    @Binding var deleting: MessageItem?

    private var fromMe: Bool { message.fromMe }
    private var media: MediaItem? { message.deleted ? nil : message.media }
    private var isVisual: Bool {
        guard let k = media?.kind else { return false }
        return k == .image || k == .sticker || k == .video || k == .gif
    }
    private var hasBubble: Bool {
        !message.text.isEmpty || media?.kind == .voice || media?.kind == .audio || media?.kind == .document
    }
    private var showAvatar: Bool { isGroup && !fromMe }
    /// How far this message is being swiped to reply.
    private var swipe: CGFloat { model.swipeId == message.id ? model.swipeOffset : 0 }

    var body: some View {
        if message.deleted {
            Text(fromMe ? "You deleted a message" : "\(message.senderName ?? "Someone") deleted a message")
                .font(.caption).foregroundStyle(.secondary)
                .frame(maxWidth: .infinity)
                .padding(.vertical, 4)
                .contextMenu { menu }
        } else {
            HStack(alignment: .bottom, spacing: 6) {
                if fromMe { Spacer(minLength: 90) }
                if showAvatar {
                    Group {
                        if grouping.last, let name = message.senderName {
                            Avatar(
                                jid: message.senderJid ?? name, name: name, path: message.senderAvatarPath,
                                size: 28, fetch: message.senderJid != nil)
                        } else {
                            Color.clear
                        }
                    }
                    .frame(width: 28, height: 28)
                }
                VStack(alignment: fromMe ? .trailing : .leading, spacing: 2) {
                    if isGroup, !fromMe, grouping.first, let name = message.senderName {
                        Text(name).font(.caption.weight(.semibold))
                            .foregroundStyle(senderColor(message.senderJid ?? name))
                            .padding(.leading, 12)
                    }
                    if let media, isVisual {
                        BubbleStack(spacing: 3) {
                            if let quote = message.quote {
                                QuoteBlock(quote: quote, inOutgoing: fromMe)
                                    .padding(5)
                                    .background { BubbleBackground(fromMe: fromMe, tail: false) }
                                    .fillsBubbleWidth()
                            }
                            MediaView(message: message, media: media, preview: $preview)
                        }
                    }
                    if hasBubble {
                        bubble
                    }
                    if message.edited || message.sending {
                        Text(message.sending ? "Sending…" : "Edited")
                            .font(.caption2.weight(.medium))
                            .foregroundStyle(message.sending ? AnyShapeStyle(.secondary) : AnyShapeStyle(accent))
                            .padding(.horizontal, 6)
                    }
                }
                .contextMenu { menu }
                .help(clock(message.ts))
                .offset(x: swipe)
                .background(alignment: .leading) {
                    // Revealed behind the bubble as it slides right.
                    Image(systemName: "arrowshape.turn.up.left.circle.fill")
                        .font(.system(size: 22))
                        .symbolRenderingMode(.palette)
                        .foregroundStyle(.white, swipe >= model.swipeThreshold ? accent : Color.secondary.opacity(0.6))
                        .opacity(min(1, swipe / model.swipeThreshold))
                        .scaleEffect(
                            swipe >= model.swipeThreshold ? 1.1 : 0.6 + 0.4 * min(1, swipe / model.swipeThreshold)
                        )
                        .animation(.snappy(duration: 0.15), value: swipe >= model.swipeThreshold)
                        .padding(.leading, 4)
                }
                if !fromMe { Spacer(minLength: 90) }
            }
            .contentShape(Rectangle())
            .onHover { inside in
                if inside {
                    model.hoveredMessage = message.id
                } else if model.hoveredMessage == message.id {
                    model.hoveredMessage = nil
                }
            }
            .background {
                if model.highlighted == message.id {
                    RoundedRectangle(cornerRadius: 10).fill(accent.opacity(0.22)).padding(-4)
                        .transition(.opacity)
                } else if model.replyingTo?.id == message.id {
                    RoundedRectangle(cornerRadius: 10).fill(accent.opacity(0.1)).padding(-4)
                        .transition(.opacity)
                }
            }
            .animation(.easeOut(duration: 0.2), value: model.replyingTo?.id == message.id)
            .animation(.easeOut(duration: 0.4), value: model.highlighted == message.id)
        }
    }

    private var bubble: some View {
        BubbleStack(spacing: 6) {
            if let quote = message.quote, !isVisual {
                QuoteBlock(quote: quote, inOutgoing: fromMe)
                    .padding(.horizontal, -6)
                    .padding(.top, -1)
                    .fillsBubbleWidth()
            }
            if let media, !isVisual {
                MediaView(message: message, media: media, preview: $preview)
            }
            if let link = message.link, media == nil {
                LinkCard(link: link, inOutgoing: fromMe)
                    .padding(.horizontal, -6)
                    .padding(.top, message.quote == nil ? -1 : 0)
                    .fillsBubbleWidth()
            }
            if !message.text.isEmpty {
                Text(Linkified.text(message.text))
                    .foregroundStyle(fromMe ? .white : .primary)
                    .tint(fromMe ? .white : accent)
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 7)
        .background {
            BubbleBackground(fromMe: fromMe, tail: grouping.last)
        }
        .frame(maxWidth: 480, alignment: fromMe ? .trailing : .leading)
        .fixedSize(horizontal: false, vertical: true)
    }

    @ViewBuilder private var menu: some View {
        if !message.deleted && !message.sending {
            Button("Reply", systemImage: "arrowshape.turn.up.left") { model.startReply(message) }
        }
        if !message.deleted && !message.text.isEmpty {
            Button("Copy", systemImage: "doc.on.doc") {
                NSPasteboard.general.clearContents()
                NSPasteboard.general.setString(message.text, forType: .string)
            }
        }
        if !message.deleted, let url = message.link.flatMap({ URL(string: $0.url) }) ?? Linkified.firstURL(message.text)
        {
            Button("Open Link", systemImage: "safari") { NSWorkspace.shared.open(url) }
            Button("Copy Link", systemImage: "link") {
                NSPasteboard.general.clearContents()
                NSPasteboard.general.setString(url.absoluteString, forType: .string)
            }
        }
        if message.canEdit {
            Button("Edit", systemImage: "pencil") { model.startEdit(message) }
        }
        Divider()
        Button("Delete…", systemImage: "trash", role: .destructive) { deleting = message }
    }
}

private struct FillsWidth: LayoutValueKey { static let defaultValue = false }

extension View {
    /// Inside a `BubbleStack`: stretch to the stack's width without making it wider.
    func fillsBubbleWidth() -> some View { layoutValue(key: FillsWidth.self, value: true) }
}

/// Leading-aligned vertical stack as wide as its widest child, where children marked
/// `fillsBubbleWidth()` count only with their natural width and then stretch to fill.
struct BubbleStack: Layout {
    var spacing: CGFloat = 6

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let w = width(proposal, subviews)
        let heights = subviews.map { $0.sizeThatFits(ProposedViewSize(width: w, height: nil)).height }
        return CGSize(width: w, height: heights.reduce(0, +) + spacing * CGFloat(max(0, subviews.count - 1)))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var y = bounds.minY
        for s in subviews {
            let h = s.sizeThatFits(ProposedViewSize(width: bounds.width, height: nil)).height
            s.place(
                at: CGPoint(x: bounds.minX, y: y), anchor: .topLeading,
                proposal: ProposedViewSize(width: bounds.width, height: h))
            y += h + spacing
        }
    }

    private func width(_ proposal: ProposedViewSize, _ subviews: Subviews) -> CGFloat {
        let limit = proposal.width ?? .infinity
        return subviews.map { s in
            let natural =
                s[FillsWidth.self] ? ProposedViewSize.unspecified : ProposedViewSize(width: proposal.width, height: nil)
            return min(s.sizeThatFits(natural).width, limit)
        }.max() ?? 0
    }
}

/// The quoted message shown at the top of a reply; click it to jump to the original.
struct QuoteBlock: View {
    @Environment(AppModel.self) private var model
    let quote: QuoteItem
    /// Drawn inside a green outgoing bubble (white text) or a grey incoming one.
    let inOutgoing: Bool

    private var tint: Color {
        if inOutgoing { return .white }
        return quote.fromMe ? accent : senderColor(quote.senderKey)
    }

    var body: some View {
        Button {
            model.jump(to: quote.id)
        } label: {
            label
        }
        .buttonStyle(.plain)
        .help("Show original message")
        .accessibilityLabel("Reply to \(quote.senderName): \(quote.text)")
    }

    private var label: some View {
        HStack(spacing: 8) {
            RoundedRectangle(cornerRadius: 2).fill(tint).frame(width: 3)
            VStack(alignment: .leading, spacing: 2) {
                Text(quote.senderName)
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(tint)
                    .lineLimit(1)
                Text(quote.text)
                    .font(.caption)
                    .foregroundStyle(inOutgoing ? AnyShapeStyle(.white.opacity(0.85)) : AnyShapeStyle(.secondary))
                    .lineLimit(2)
                    .multilineTextAlignment(.leading)
            }
            .padding(.vertical, 5)
            Spacer(minLength: 0)
            if let path = quote.thumbPath, let img = ImageCache.shared.image(path) {
                Image(nsImage: img).resizable().scaledToFill()
                    .frame(width: 40, height: 40)
                    .clipShape(RoundedRectangle(cornerRadius: 6))
            }
        }
        .padding(.trailing, quote.thumbPath == nil ? 10 : 4)
        .padding(.vertical, quote.thumbPath == nil ? 0 : 4)
        .padding(.leading, 0)
        .frame(minWidth: 120, alignment: .leading)
        .fixedSize(horizontal: false, vertical: true)
        .background(
            RoundedRectangle(cornerRadius: 10, style: .continuous)
                .fill(inOutgoing ? AnyShapeStyle(.black.opacity(0.16)) : AnyShapeStyle(.primary.opacity(0.07)))
        )
        .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
        .contentShape(Rectangle())
    }
}

/// Preview card of a link (title, description, thumbnail) like WhatsApp and Messages show.
/// Wide thumbnails go on top as a banner; square ones sit small on the left.
struct LinkCard: View {
    let link: LinkItem
    /// Drawn inside a green outgoing bubble (white text) or a grey incoming one.
    let inOutgoing: Bool

    private var image: NSImage? { link.thumbPath.flatMap { ImageCache.shared.image($0) } }
    private var secondary: AnyShapeStyle { inOutgoing ? AnyShapeStyle(.white.opacity(0.8)) : AnyShapeStyle(.secondary) }

    var body: some View {
        Button {
            if let url = URL(string: link.url) { NSWorkspace.shared.open(url) }
        } label: {
            label
        }
        .buttonStyle(.plain)
        .help(link.url)
        .accessibilityLabel("Link: \(link.title.isEmpty ? link.domain : link.title)")
    }

    private var label: some View {
        let img = image
        let wide = img != nil && link.thumbWide
        return VStack(alignment: .leading, spacing: 0) {
            if let img, wide {
                Color.clear
                    .frame(height: 150)
                    .overlay { Image(nsImage: img).resizable().scaledToFill() }
                    .clipped()
            }
            HStack(alignment: .top, spacing: 10) {
                if let img, !wide {
                    Image(nsImage: img).resizable().scaledToFill()
                        .frame(width: 56, height: 56)
                        .clipShape(RoundedRectangle(cornerRadius: 6))
                }
                VStack(alignment: .leading, spacing: 2) {
                    if !link.title.isEmpty {
                        Text(link.title)
                            .font(.callout.weight(.semibold))
                            .foregroundStyle(inOutgoing ? AnyShapeStyle(.white) : AnyShapeStyle(.primary))
                            .lineLimit(2)
                    }
                    if !link.description.isEmpty {
                        Text(link.description)
                            .font(.caption)
                            .foregroundStyle(secondary)
                            .lineLimit(2)
                    }
                    Text(link.domain)
                        .font(.caption2)
                        .foregroundStyle(secondary)
                        .lineLimit(1)
                }
                .multilineTextAlignment(.leading)
                Spacer(minLength: 0)
            }
            .padding(8)
        }
        .frame(minWidth: 240, idealWidth: 300, alignment: .leading)
        .fixedSize(horizontal: false, vertical: true)
        .background(
            RoundedRectangle(cornerRadius: 10, style: .continuous)
                .fill(inOutgoing ? AnyShapeStyle(.black.opacity(0.16)) : AnyShapeStyle(.primary.opacity(0.07)))
        )
        .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
        .contentShape(Rectangle())
    }
}

/// Message text with web links made clickable.
enum Linkified {
    private static let detector = try? NSDataDetector(types: NSTextCheckingResult.CheckingType.link.rawValue)
    private static let cache = NSCache<NSString, NSAttributedString>()

    static func text(_ s: String) -> AttributedString {
        if let hit = cache.object(forKey: s as NSString) { return AttributedString(hit) }
        var out = AttributedString(s)
        for match in matches(s) {
            guard let url = match.url, let r = Range(match.range, in: s),
                let lo = AttributedString.Index(r.lowerBound, within: out),
                let hi = AttributedString.Index(r.upperBound, within: out)
            else { continue }
            out[lo..<hi].link = url
            out[lo..<hi].underlineStyle = .single
        }
        cache.setObject(NSAttributedString(out), forKey: s as NSString)
        return out
    }

    static func firstURL(_ s: String) -> URL? { matches(s).first?.url }

    /// Web links only: skip `mailto:` and phone numbers the detector also reports as links.
    private static func matches(_ s: String) -> [NSTextCheckingResult] {
        guard let detector, s.contains(".") else { return [] }
        return detector.matches(in: s, range: NSRange(s.startIndex..., in: s)).filter {
            guard let scheme = $0.url?.scheme?.lowercased() else { return false }
            return scheme == "http" || scheme == "https"
        }
    }
}

/// Rounded bubble with the Messages tail on the last bubble of a group.
struct BubbleBackground: View {
    let fromMe: Bool
    let tail: Bool

    var body: some View {
        let fill = fromMe ? outgoingBubble : incomingBubble
        ZStack(alignment: fromMe ? .bottomTrailing : .bottomLeading) {
            RoundedRectangle(cornerRadius: 18, style: .continuous).fill(fill)
            if tail {
                BubbleTail()
                    .fill(fill)
                    .frame(width: 15, height: 17)
                    .scaleEffect(x: fromMe ? 1 : -1, y: 1)
                    .offset(x: fromMe ? 5 : -5)
            }
        }
    }
}

/// Tail drawn for an outgoing bubble (pointing right); mirrored for incoming ones.
/// The left part overlaps the bubble; the rest fills the rounded corner and curls out.
struct BubbleTail: Shape {
    func path(in r: CGRect) -> Path {
        let w = r.width
        let h = r.height
        var p = Path()
        p.move(to: CGPoint(x: 0, y: 0))
        p.addLine(to: CGPoint(x: w * 0.6, y: 0))
        p.addCurve(
            to: CGPoint(x: w, y: h),
            control1: CGPoint(x: w * 0.6, y: h * 0.62),
            control2: CGPoint(x: w * 0.78, y: h * 0.9))
        p.addCurve(
            to: CGPoint(x: w * 0.1, y: h * 0.84),
            control1: CGPoint(x: w * 0.62, y: h * 1.04),
            control2: CGPoint(x: w * 0.3, y: h))
        p.addLine(to: CGPoint(x: 0, y: h * 0.6))
        p.closeSubpath()
        return p
    }
}

struct MediaView: View {
    @Environment(AppModel.self) private var model
    let message: MessageItem
    let media: MediaItem
    @Binding var preview: URL?

    private var onBlue: Bool { message.fromMe }

    var body: some View {
        switch media.kind {
        case .image, .sticker:
            visual(showPlay: false)
                .onAppear { model.ensureDownloaded(message) }
                .onTapGesture {
                    if media.kind == .image {
                        model.withMedia(message) { m in preview = m.media?.localPath.map(URL.init(fileURLWithPath:)) }
                    }
                }
        case .video, .gif:
            visual(showPlay: true)
                .onTapGesture {
                    model.withMedia(message) { m in preview = m.media?.localPath.map(URL.init(fileURLWithPath:)) }
                }
        case .voice, .audio:
            AudioRow(message: message, media: media, onBlue: onBlue)
        case .document:
            HStack(spacing: 10) {
                Image(systemName: "doc.fill").font(.system(size: 26))
                    .foregroundStyle(onBlue ? AnyShapeStyle(.white) : AnyShapeStyle(accent))
                VStack(alignment: .leading) {
                    Text(media.fileName ?? "Document").lineLimit(1)
                    Text(media.askingPhone ? "Asking your phone…" : sizeLabel(media.size)).font(.caption).opacity(0.7)
                }
                .foregroundStyle(onBlue ? .white : .primary)
                Spacer(minLength: 12)
                if media.downloading {
                    ProgressView().controlSize(.small)
                } else {
                    Button {
                        model.withMedia(message) { m in
                            if let p = m.media?.localPath { NSWorkspace.shared.open(URL(fileURLWithPath: p)) }
                        }
                    } label: {
                        Image(
                            systemName: media.localPath == nil
                                ? "arrow.down.circle.fill" : "arrow.up.forward.circle.fill"
                        )
                        .font(.title2)
                        .foregroundStyle(onBlue ? AnyShapeStyle(.white) : AnyShapeStyle(accent))
                    }
                    .buttonStyle(.plain)
                    .help(media.localPath == nil ? "Download" : "Open")
                }
            }
            .frame(minWidth: 230)
        }
    }

    private var size: CGSize {
        if media.kind == .sticker { return CGSize(width: 150, height: 150) }
        let w = CGFloat(max(media.width, 1))
        let h = CGFloat(max(media.height, 1))
        if media.width == 0 || media.height == 0 { return CGSize(width: 300, height: 220) }
        let scale = min(320 / w, 320 / h, 1)
        return CGSize(width: max(w * scale, 120), height: max(h * scale, 80))
    }

    @ViewBuilder private func visual(showPlay: Bool) -> some View {
        let path =
            (media.kind == .image || media.kind == .sticker) ? (media.localPath ?? media.thumbPath) : media.thumbPath
        ZStack {
            if let path, let image = ImageCache.shared.image(path) {
                Image(nsImage: image).resizable().scaledToFill()
            } else {
                Rectangle().fill(.quaternary)
            }
            if media.downloading {
                VStack(spacing: 8) {
                    ProgressView().controlSize(.large)
                        .padding(10).glassEffect(.regular, in: .circle)
                    if media.askingPhone {
                        Text("Asking your phone…").font(.caption)
                            .padding(.horizontal, 8).padding(.vertical, 3)
                            .glassEffect(.regular, in: .capsule)
                    }
                }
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
        .clipShape(.rect(cornerRadius: media.kind == .sticker ? 0 : 18, style: .continuous))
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
    let onBlue: Bool

    var body: some View {
        let playing = model.playback.playingId == message.id
        let progress =
            playing && model.playback.duration > 0 ? min(model.playback.position / model.playback.duration, 1) : 0
        let tint: Color = onBlue ? .white : accent
        HStack(spacing: 10) {
            Button {
                model.togglePlay(message)
            } label: {
                Group {
                    if media.downloading {
                        ProgressView().controlSize(.small)
                    } else {
                        Image(systemName: playing && !model.playback.paused ? "pause.fill" : "play.fill")
                            .font(.system(size: 15, weight: .semibold))
                            .contentTransition(.symbolEffect(.replace))
                    }
                }
                .frame(width: 22, height: 22)
                .foregroundStyle(tint)
            }
            .buttonStyle(.plain)
            Waveform(levels: Array(media.waveform), seed: message.id, progress: progress, tint: tint) { fraction in
                model.seek(message, to: fraction)
            }
            .frame(width: 170, height: 26)
            Text(
                media.askingPhone
                    ? "Asking your phone…"
                    : media.failed ? "Failed" : duration(playing ? UInt32(model.playback.position) : media.seconds)
            )
            .font(.caption.monospacedDigit())
            .foregroundStyle(onBlue ? .white.opacity(0.85) : .secondary)
            .frame(minWidth: 30, alignment: .leading)
        }
    }
}

/// Voice-note waveform from the message's real levels; click or drag to seek.
struct Waveform: View {
    let levels: [UInt8]
    let seed: String
    let progress: Double
    let tint: Color
    let onSeek: (Double) -> Void
    @State private var dragging: Double?

    private let barCount = 36

    var body: some View {
        let bars = resampled
        let shown = dragging ?? progress
        GeometryReader { geo in
            let gap: CGFloat = 2
            let w = max(1.5, (geo.size.width - CGFloat(bars.count - 1) * gap) / CGFloat(bars.count))
            HStack(alignment: .center, spacing: gap) {
                ForEach(bars.indices, id: \.self) { i in
                    Capsule()
                        .fill((Double(i) + 0.5) / Double(bars.count) <= shown ? tint : tint.opacity(0.35))
                        .frame(width: w, height: max(3, geo.size.height * bars[i]))
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .contentShape(.rect)
            .gesture(
                DragGesture(minimumDistance: 0)
                    .onChanged { v in dragging = min(max(v.location.x / geo.size.width, 0), 1) }
                    .onEnded { v in
                        let f = min(max(v.location.x / geo.size.width, 0), 1)
                        dragging = nil
                        onSeek(f)
                    }
            )
        }
    }

    /// Real levels squeezed to `barCount` bars (peak per bucket); a stable placeholder until they're known.
    private var resampled: [CGFloat] {
        guard !levels.isEmpty else {
            var h: UInt64 = 1_469_598_103_934_665_603
            for b in seed.utf8 { h = (h ^ UInt64(b)) &* 1_099_511_628_211 }
            return (0..<barCount).map { _ in
                h = h &* 6_364_136_223_846_793_005 &+ 1_442_695_040_888_963_407
                return 0.15 + CGFloat((h >> 33) % 300) / 1000
            }
        }
        let peak = CGFloat(max(levels.max() ?? 1, 1))
        return (0..<barCount).map { i in
            let lo = i * levels.count / barCount
            let hi = max(lo + 1, (i + 1) * levels.count / barCount)
            let v = CGFloat(levels[lo..<min(hi, levels.count)].max() ?? 0)
            return max(0.12, v / peak)
        }
    }
}

// MARK: - Composer

struct Composer: View {
    @Environment(AppModel.self) private var model
    @FocusState private var focused: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let editing = model.editing {
                HStack(spacing: 6) {
                    Image(systemName: "pencil").foregroundStyle(accent)
                    Text("Editing").font(.callout.bold()).foregroundStyle(accent)
                    Text(editing.text).lineLimit(1).foregroundStyle(.secondary)
                    Spacer()
                    Button("Cancel", systemImage: "xmark.circle.fill") { model.cancelEdit() }
                        .labelStyle(.iconOnly).buttonStyle(.plain).foregroundStyle(.secondary)
                        .keyboardShortcut(.escape, modifiers: [])
                }
                .padding(.horizontal, 14).padding(.vertical, 8)
                .glassEffect(.regular, in: .capsule)
            }
            if let reply = model.replyingTo {
                ReplyBanner(message: reply)
            }
            if let link = model.draftLink {
                DraftLinkBanner(draft: link)
            }
            if !model.attachments.isEmpty {
                ScrollView(.horizontal) {
                    HStack {
                        ForEach(model.attachments, id: \.self) { url in
                            HStack(spacing: 6) {
                                Image(systemName: icon(for: url))
                                Text(url.lastPathComponent).lineLimit(1)
                                Button {
                                    model.attachments.removeAll { $0 == url }
                                } label: {
                                    Image(systemName: "xmark.circle.fill")
                                }
                                .buttonStyle(.plain).foregroundStyle(.secondary)
                            }
                            .padding(.horizontal, 10).padding(.vertical, 6)
                            .glassEffect(.regular, in: .capsule)
                        }
                    }
                }
                .scrollIndicators(.never)
            }
            GlassEffectContainer(spacing: 10) {
                if model.recording.active {
                    VoiceBar()
                } else {
                    inputRow
                }
            }
        }
        .padding(.horizontal, 14)
        .padding(.bottom, 12)
        .padding(.top, 6)
    }

    private var inputRow: some View {
        @Bindable var model = model
        let canSend = !model.draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || !model.attachments.isEmpty
        return HStack(alignment: .bottom, spacing: 10) {
            if model.editing == nil {
                Button {
                    model.pickFiles()
                } label: {
                    Image(systemName: "plus").font(.system(size: 16, weight: .semibold))
                        .frame(width: 34, height: 34)
                }
                .buttonStyle(.plain)
                .glassEffect(.regular.interactive(), in: .circle)
                .help("Attach photos, videos or files (or drop them on the chat)")
            }
            HStack(alignment: .bottom, spacing: 6) {
                TextField(
                    model.attachments.isEmpty ? (model.replyingTo == nil ? "Message" : "Reply") : "Add a caption",
                    text: $model.draft, axis: .vertical
                )
                .textFieldStyle(.plain)
                .lineLimit(1...8)
                .padding(.vertical, 8)
                .focused($focused)
                .onSubmit { model.send() }
                if canSend || model.editing != nil {
                    Button {
                        model.send()
                    } label: {
                        Image(systemName: model.editing == nil ? "arrow.up.circle.fill" : "checkmark.circle.fill")
                            .font(.system(size: 26))
                            .symbolRenderingMode(.palette)
                            .foregroundStyle(.white, accent)
                    }
                    .buttonStyle(.plain)
                    .keyboardShortcut(.return, modifiers: .command)
                    .padding(.bottom, 3)
                    .transition(.scale.combined(with: .opacity))
                } else {
                    Button {
                        model.recordVoice()
                    } label: {
                        Image(systemName: "waveform").font(.system(size: 17, weight: .medium))
                            .foregroundStyle(.secondary)
                            .frame(width: 26, height: 30)
                    }
                    .buttonStyle(.plain)
                    .help("Record a voice note")
                    .padding(.bottom, 1)
                }
            }
            .padding(.leading, 14)
            .padding(.trailing, 5)
            .frame(minHeight: 34)
            .glassEffect(.regular, in: .rect(cornerRadius: 18, style: .continuous))
        }
        .animation(.snappy(duration: 0.2), value: canSend)
        .onAppear { focused = true }
        .onChange(of: model.editing?.id) { _, _ in focused = true }
        .onChange(of: model.replyingTo?.id) { _, _ in focused = true }
    }

    private func icon(for url: URL) -> String {
        guard let type = UTType(filenameExtension: url.pathExtension) else { return "doc" }
        if type.conforms(to: .image) { return "photo" }
        if type.conforms(to: .movie) { return "film" }
        if type.conforms(to: .audio) { return "waveform" }
        return "doc"
    }
}

/// Preview of the link being typed, as it will be sent; ✕ sends the link as plain text.
struct DraftLinkBanner: View {
    @Environment(AppModel.self) private var model
    let draft: DraftLink

    var body: some View {
        HStack(spacing: 10) {
            if let p = draft.preview {
                if let path = p.thumbPath, let img = ImageCache.shared.image(path) {
                    Image(nsImage: img).resizable().scaledToFill()
                        .frame(width: 44, height: 44)
                        .clipShape(RoundedRectangle(cornerRadius: 6))
                }
                VStack(alignment: .leading, spacing: 1) {
                    Text(p.title.isEmpty ? p.domain : p.title).font(.callout.weight(.semibold)).lineLimit(1)
                    if !p.description.isEmpty {
                        Text(p.description).font(.caption).foregroundStyle(.secondary).lineLimit(1)
                    }
                    Text(p.domain).font(.caption2).foregroundStyle(.secondary).lineLimit(1)
                }
            } else {
                ProgressView().controlSize(.small)
                Text("Loading preview…").font(.callout).foregroundStyle(.secondary)
            }
            Spacer(minLength: 0)
            Button("Remove preview", systemImage: "xmark.circle.fill") { model.dismissDraftLink() }
                .labelStyle(.iconOnly).buttonStyle(.plain).foregroundStyle(.secondary)
                .help("Send the link without a preview")
        }
        .padding(.horizontal, 12).padding(.vertical, 8)
        .glassEffect(.regular, in: .rect(cornerRadius: 16, style: .continuous))
    }
}

/// "Replying to …" above the composer: who and what is being answered, with a way out.
struct ReplyBanner: View {
    @Environment(AppModel.self) private var model
    let message: MessageItem

    private var title: String { message.fromMe ? "You" : (message.senderName ?? model.header?.name ?? "") }
    private var tint: Color {
        message.fromMe ? accent : senderColor(message.senderJid ?? message.senderName ?? model.selected ?? "")
    }
    private var thumb: NSImage? {
        guard let media = message.media else { return nil }
        let isPicture = media.kind == .image || media.kind == .sticker
        let path = media.thumbPath ?? (isPicture ? media.localPath : nil)
        return path.flatMap { ImageCache.shared.image($0) }
    }

    var body: some View {
        HStack(spacing: 10) {
            RoundedRectangle(cornerRadius: 2).fill(tint).frame(width: 3, height: 32)
            VStack(alignment: .leading, spacing: 1) {
                Text("Replying to \(title)").font(.caption.weight(.semibold)).foregroundStyle(tint)
                Text(summary(message)).font(.callout).foregroundStyle(.secondary).lineLimit(1)
            }
            Spacer(minLength: 0)
            if let thumb {
                Image(nsImage: thumb).resizable().scaledToFill()
                    .frame(width: 34, height: 34)
                    .clipShape(RoundedRectangle(cornerRadius: 6))
            }
            Button("Cancel reply", systemImage: "xmark.circle.fill") { model.cancelReply() }
                .labelStyle(.iconOnly).buttonStyle(.plain).foregroundStyle(.secondary)
                .keyboardShortcut(.escape, modifiers: [])
                .help("Cancel reply (Esc)")
        }
        .padding(.horizontal, 12).padding(.vertical, 8)
        .glassEffect(.regular, in: .rect(cornerRadius: 16, style: .continuous))
        .contentShape(Rectangle())
        .onTapGesture { model.jump(to: message.id) }
    }
}

/// One-line description of a message: its text, or what kind of media it is.
func summary(_ m: MessageItem) -> String {
    if !m.text.isEmpty { return m.text.split(separator: "\n").first.map(String.init) ?? m.text }
    guard let media = m.media else { return "" }
    switch media.kind {
    case .image: return "📷 Photo"
    case .video: return "🎥 Video"
    case .gif: return "GIF"
    case .audio: return "🎵 Audio"
    case .voice: return "🎤 Voice message (\(duration(media.seconds)))"
    case .document: return "📄 \(media.fileName ?? "Document")"
    case .sticker: return "Sticker"
    }
}

struct VoiceBar: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        let r = model.recording
        let previewing = model.playback.playingId == "__voice_preview__"
        HStack(spacing: 10) {
            Button {
                model.discardVoice()
            } label: {
                Image(systemName: "trash").frame(width: 34, height: 34)
            }
            .buttonStyle(.plain).foregroundStyle(.red)
            .glassEffect(.regular.interactive(), in: .circle)
            .help("Discard")

            HStack(spacing: 10) {
                if r.paused {
                    Button {
                        model.core.voicePreviewToggle()
                    } label: {
                        Image(systemName: previewing && !model.playback.paused ? "pause.fill" : "play.fill")
                            .foregroundStyle(accent).frame(width: 22)
                    }
                    .buttonStyle(.plain)
                    Waveform(
                        levels: model.recordLevels.map { UInt8(min(100, sqrt(max($0, 0)) * 100)) }, seed: "recording",
                        progress: previewing && model.playback.duration > 0
                            ? min(model.playback.position / model.playback.duration, 1) : 0,
                        tint: accent
                    ) { fraction in
                        if !previewing { model.core.voicePreviewToggle() }
                        model.core.seek(fraction: fraction)
                    }
                    .frame(height: 24)
                    Text(duration(UInt32(previewing ? model.playback.position : r.seconds))).monospacedDigit()
                    Button {
                        model.recordVoice()
                    } label: {
                        Image(systemName: "mic.fill").foregroundStyle(.red).frame(width: 22)
                    }
                    .buttonStyle(.plain).help("Continue recording")
                } else {
                    Image(systemName: "record.circle.fill").foregroundStyle(.red).symbolEffect(.pulse)
                    Text(duration(UInt32(r.seconds))).monospacedDigit()
                    LiveWaveform(levels: model.recordLevels)
                        .frame(height: 24)
                    Button {
                        model.pauseVoice()
                    } label: {
                        Image(systemName: "pause.fill").foregroundStyle(.red).frame(width: 22)
                    }
                    .buttonStyle(.plain).help("Pause and listen")
                }
                Button {
                    model.sendVoice()
                } label: {
                    Image(systemName: "arrow.up.circle.fill").font(.system(size: 26))
                        .symbolRenderingMode(.palette).foregroundStyle(.white, accent)
                }
                .buttonStyle(.plain).help("Send voice note")
            }
            .padding(.leading, 14).padding(.trailing, 5)
            .frame(minHeight: 34)
            .glassEffect(.regular, in: .capsule)
        }
    }
}

/// Scrolling waveform of the last few seconds of microphone input, newest on the right.
struct LiveWaveform: View {
    let levels: [Float]
    private let barCount = 48

    var body: some View {
        let recent = Array(levels.suffix(barCount))
        let bars = Array(repeating: Float(0), count: barCount - recent.count) + recent
        GeometryReader { geo in
            let gap: CGFloat = 2
            let w = max(1.5, (geo.size.width - CGFloat(barCount - 1) * gap) / CGFloat(barCount))
            HStack(alignment: .center, spacing: gap) {
                ForEach(bars.indices, id: \.self) { i in
                    Capsule()
                        .fill(Color.red.opacity(i < barCount - recent.count ? 0.25 : 0.9))
                        .frame(width: w, height: max(3, geo.size.height * CGFloat(min(1, sqrt(max(bars[i], 0)) * 1.3))))
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .animation(.linear(duration: 0.1), value: levels.count)
        }
    }
}

// MARK: - Helpers

/// WhatsApp-style per-person name colours in groups: a fixed palette picked by a stable hash of the jid.
private let senderPalette: [Color] = [
    Color(red: 0.89, green: 0.26, blue: 0.64), Color(red: 0.12, green: 0.48, blue: 0.93),
    Color(red: 0.13, green: 0.60, blue: 0.33), Color(red: 0.88, green: 0.42, blue: 0.10),
    Color(red: 0.56, green: 0.33, blue: 0.90), Color(red: 0.02, green: 0.60, blue: 0.66),
    Color(red: 0.84, green: 0.20, blue: 0.24), Color(red: 0.72, green: 0.53, blue: 0.02),
    Color(red: 0.33, green: 0.42, blue: 0.96), Color(red: 0.42, green: 0.60, blue: 0.10),
    Color(red: 0.93, green: 0.35, blue: 0.45), Color(red: 0.27, green: 0.55, blue: 0.78),
]

func senderColor(_ key: String) -> Color {
    var h: UInt64 = 1_469_598_103_934_665_603
    for b in key.utf8 { h = (h ^ UInt64(b)) &* 1_099_511_628_211 }
    return senderPalette[Int(h % UInt64(senderPalette.count))]
}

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
    let cal = Calendar.current
    if cal.isDateInToday(d) { return clockFormatter.string(from: d) }
    if cal.isDateInYesterday(d) { return "Yesterday" }
    if let days = cal.dateComponents([.day], from: cal.startOfDay(for: d), to: cal.startOfDay(for: .now)).day, days < 7
    {
        return d.formatted(.dateTime.weekday(.wide))
    }
    return shortDateFormatter.string(from: d)
}

func sameDay(_ a: Int64, _ b: Int64) -> Bool { Calendar.current.isDate(date(a), inSameDayAs: date(b)) }

func duration(_ secs: UInt32) -> String { String(format: "%d:%02d", secs / 60, secs % 60) }

func sizeLabel(_ bytes: UInt64) -> String {
    bytes == 0 ? "" : ByteCountFormatter.string(fromByteCount: Int64(bytes), countStyle: .file)
}
