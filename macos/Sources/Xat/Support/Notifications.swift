import UserNotifications
import XatCore

/// Shows messages outside the window of Xat.
@MainActor
protocol Notifier {
    func apply(_ changes: NotificationChanges)
}

/// The Notification Center of macOS.
@MainActor
final class SystemNotifier: NSObject, Notifier {
    /// The user clicked a notification of this chat.
    var open: ((String) -> Void)?

    /// `nil` outside an app bundle (`swift run`), where macOS has no notifications and stops the program.
    static func make() -> SystemNotifier? {
        Bundle.main.bundleURL.pathExtension == "app" ? SystemNotifier() : nil
    }

    /// Create it before the app finishes launching, or a click that opens Xat is lost.
    override private init() {
        super.init()
        let center = UNUserNotificationCenter.current()
        center.delegate = self
        // macOS asks the user only the first time.
        center.requestAuthorization(options: [.alert, .sound]) { @Sendable _, error in
            if let error { NSLog("Notifications are not available: \(error.localizedDescription)") }
        }
    }

    func apply(_ changes: NotificationChanges) {
        if !changes.remove.isEmpty { remove(chats: Set(changes.remove)) }
        for item in changes.show { show(item) }
    }

    private func show(_ item: NotificationItem) {
        let content = UNMutableNotificationContent()
        content.title = item.chatName
        if let sender = item.sender { content.subtitle = sender }
        content.body = item.text
        content.sound = .default
        // Groups the notifications of each chat, and says which one to open.
        content.threadIdentifier = item.chat
        let request = UNNotificationRequest(identifier: item.id, content: content, trigger: nil)
        UNUserNotificationCenter.current().add(request)
    }

    private func remove(chats: Set<String>) {
        UNUserNotificationCenter.current().getDeliveredNotifications { @Sendable delivered in
            let read = delivered.map(\.request).filter { chats.contains($0.content.threadIdentifier) }
            UNUserNotificationCenter.current().removeDeliveredNotifications(withIdentifiers: read.map(\.identifier))
        }
    }
}

extension SystemNotifier: UNUserNotificationCenterDelegate {
    /// With its window closed Xat can still be the active app, and macOS would show nothing.
    nonisolated func userNotificationCenter(
        _ center: UNUserNotificationCenter, willPresent notification: UNNotification,
        withCompletionHandler completionHandler: @escaping (UNNotificationPresentationOptions) -> Void
    ) {
        completionHandler([.banner, .list, .sound])
    }

    nonisolated func userNotificationCenter(
        _ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse,
        withCompletionHandler completionHandler: @escaping () -> Void
    ) {
        let chat = response.notification.request.content.threadIdentifier
        Task { @MainActor in open?(chat) }
        completionHandler()
    }
}
