import AppKit
import QuickLook
import SwiftUI
import UniformTypeIdentifiers
import XatCore

struct ConversationView: View {
    @Environment(AppModel.self) private var model
    @State private var deleting: MessageItem?
    @State private var dropTargeted = false
    @State private var scrollMonitor: Any?

    var body: some View {
        @Bindable var model = model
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
                        MessageRow(message: m, isGroup: isGroup, grouping: g, deleting: $deleting)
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
        .overlay(alignment: .top) { ToolbarFade() }
        .safeAreaInset(edge: .bottom) { Composer() }
        .navigationTitle(model.header?.name ?? "")
        .toolbar(removing: .title)
        .toolbarBackgroundVisibility(.hidden, for: .windowToolbar)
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
        .quickLookPreview($model.preview)
        .onDrop(of: [.fileURL], isTargeted: $dropTargeted) { providers in
            let composer = model.composer
            for p in providers {
                _ = p.loadObject(ofClass: URL.self) { url, _ in
                    if let url { Task { @MainActor in composer.attachments.append(url) } }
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
                Button("Delete for Everyone", role: .destructive) { model.delete(m, forEveryone: true) }
            }
            Button("Delete for Me", role: .destructive) { model.delete(m, forEveryone: false) }
            Button("Cancel", role: .cancel) {}
        }
    }
}

struct TimestampLabel: View {
    let ts: Int64

    var body: some View {
        Text("\(Text(dayPart).fontWeight(.semibold)) \(clock(ts))")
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

extension AppModel {
    /// Returns true when the event was a swipe on a message; the others go on to the scroll view.
    fileprivate func handleScroll(_ event: NSEvent) -> Bool {
        let inMomentum = !event.hasPreciseScrollingDeltas || !event.momentumPhase.isEmpty
        let phase: SwipeModel.Phase =
            switch event.phase {
            case _ where inMomentum: .other
            case .began: .began
            case .changed: .changed
            case .ended: .ended
            case .cancelled: .cancelled
            default: .other
            }
        let isRelease = phase == .ended || phase == .cancelled
        let outcome = withAnimation(isRelease ? .snappy : nil) {
            swipe.handle(phase, dx: event.scrollingDeltaX, dy: event.scrollingDeltaY, canReply: canReply)
        }
        switch outcome {
        case .ignored: return false
        case .taken: break
        case .crossedThreshold:
            NSHapticFeedbackManager.defaultPerformer.perform(.alignment, performanceTime: .now)
        case .reply(let id): reply(to: id)
        }
        return true
    }
}
