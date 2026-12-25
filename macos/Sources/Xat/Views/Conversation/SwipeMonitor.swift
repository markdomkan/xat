import AppKit
import SwiftUI

extension View {
    /// A two-finger swipe on a message of this view replies to it.
    func swipesToReply() -> some View { modifier(SwipeMonitor()) }
}

private struct SwipeMonitor: ViewModifier {
    @Environment(AppModel.self) private var model
    @State private var monitor: Any?

    func body(content: Content) -> some View {
        content
            .onAppear {
                let conversation = model.conversation
                monitor = NSEvent.addLocalMonitorForEvents(matching: .scrollWheel) { event in
                    nonisolated(unsafe) let scroll = event
                    let isTaken = MainActor.assumeIsolated { conversation.handleScroll(scroll) }
                    return isTaken ? nil : event
                }
            }
            .onDisappear {
                if let monitor { NSEvent.removeMonitor(monitor) }
                monitor = nil
            }
    }
}

extension ConversationModel {
    /// Returns true when the event was a swipe on a message; the others go on to the scroll view.
    fileprivate func handleScroll(_ event: NSEvent) -> Bool {
        let phase = SwipeModel.Phase(event)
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

extension SwipeModel.Phase {
    fileprivate init(_ event: NSEvent) {
        // A mouse wheel, or what goes on moving after lifting the fingers.
        guard event.hasPreciseScrollingDeltas, event.momentumPhase.isEmpty else {
            self = .other
            return
        }
        self =
            switch event.phase {
            case .began: .began
            case .changed: .changed
            case .ended: .ended
            case .cancelled: .cancelled
            default: .other
            }
    }
}
