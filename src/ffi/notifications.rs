//! What the core tells the user without being asked.

use super::XatCore;
use crate::application::accounts::Account;
use crate::application::notifications::Notification;

/// A message to tell the user about.
#[derive(uniffi::Record, Clone, PartialEq)]
pub struct NotificationItem {
    /// The chat to open when the user clicks it.
    pub chat: String,
    /// Id of the message.
    pub id: String,
    pub chat_name: String,
    /// Who wrote it, in groups.
    pub sender: Option<String>,
    pub text: String,
}

impl NotificationItem {
    fn new(account: &Account, notification: Notification) -> Self {
        Self {
            chat: account.key(&notification.chat),
            id: notification.id,
            chat_name: notification.chat_name,
            sender: notification.sender,
            text: notification.text,
        }
    }
}

/// What to change in the notifications of the system: first remove, then show.
#[derive(uniffi::Record, Clone, Default)]
pub struct NotificationChanges {
    /// Chats that were read.
    pub remove: Vec<String>,
    pub show: Vec<NotificationItem>,
}

#[uniffi::export]
impl XatCore {
    /// Messages to tell the user about, and chats whose notifications are no longer needed, once.
    /// The core decides which: only new ones, while Xat is not in front, of chats not muted.
    pub fn take_notifications(&self) -> NotificationChanges {
        let mut changes = NotificationChanges::default();
        for account in self.accounts.iter() {
            let pending = std::mem::take(&mut account.state().notifications);
            let read = pending.read.iter().map(|chat| account.key(chat));
            changes.remove.extend(read);
            let show = pending.show.into_iter();
            let show = show.map(|n| NotificationItem::new(account, n));
            changes.show.extend(show);
        }
        changes
    }

    /// Error or info message for the UI to show once.
    pub fn take_toast(&self) -> Option<String> {
        self.accounts.iter().find_map(|a| a.state().toast.take())
    }
}
