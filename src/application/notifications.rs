//! Which messages the user is told about while Xat is not in front.

use super::AppState;
use crate::domain::{Chats, Kind, Message};
use crate::texts::shown;

/// A message that did not arrive at once is only news for this long, in seconds.
const NEWS: i64 = 2 * 60;
/// Being mentioned or not is what decides for a muted chat: with `true` a mention is shown anyway.
const MENTIONS_BREAK_MUTE: bool = true;
/// Characters of the text. The systems show a few lines, and Windows refuses big notifications.
const MAX_TEXT: usize = 300;

#[derive(Debug, Clone, PartialEq)]
pub struct Notification {
    pub chat: String,
    /// Id of the message.
    pub id: String,
    pub chat_name: String,
    /// Who wrote it, in groups.
    pub sender: Option<String>,
    pub text: String,
}

/// What the app has to change in the notifications of the system.
#[derive(Debug, Default, PartialEq)]
pub struct Pending {
    /// Chats read here: their notifications are of no use now.
    pub read: Vec<String>,
    /// New ones, to show after removing those.
    pub show: Vec<Notification>,
}

/// A message arrived and is in the chat. `late` if it could have been waiting for a while: it was
/// sent while Xat was not connected, or could not be read at first.
pub fn received(st: &mut AppState, chat: &str, id: &str, late: bool) {
    let chat = st.data.people.canonical(chat);
    let Some(message) = st.data.message(&chat, id) else {
        return;
    };
    let is_old = late && st.now() - message.ts > NEWS;
    if is_old || is_seen(st, message) || is_silenced(st, &chat, message) {
        return;
    }
    let notification = notification(&st.data, chat, message);
    st.notifications.show.push(notification);
}

/// Whether the user knows about it already.
fn is_seen(st: &AppState, message: &Message) -> bool {
    st.attention.foreground || message.from_me || st.data.read_elsewhere.contains(&message.id)
}

fn is_silenced(st: &AppState, chat: &str, message: &Message) -> bool {
    let is_me = |id: &String| st.data.people.is_me(id);
    let breaks_mute = MENTIONS_BREAK_MUTE && message.mentions.iter().any(is_me);
    st.data.ids.kind(chat) == Kind::Hidden || (st.data.is_muted(chat, st.now()) && !breaks_mute)
}

fn notification(chats: &Chats, chat: String, message: &Message) -> Notification {
    let message = chats.named(message);
    let text = if message.text.is_empty() {
        message.headline()
    } else {
        shown(&message.text)
    };
    let sender = || chats.sender_name(&message);
    Notification {
        id: message.id.clone(),
        chat_name: chats.display_name(&chat),
        sender: chats.is_group(&chat).then(sender),
        text: shorten(text),
        chat,
    }
}

/// The user has read a chat.
pub fn read(st: &mut AppState, chat: &str) {
    st.notifications.show.retain(|n| n.chat != chat);
    st.notifications.read.push(chat.to_string());
}

fn shorten(text: String) -> String {
    match text.char_indices().nth(MAX_TEXT) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/notifications.rs"]
mod tests;
