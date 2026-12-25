//! What the user is looking at, and what follows from it: which messages are read, and who we
//! want to know about.

use super::notifications;
use super::{AppState, Status};
use crate::domain::Kind;

#[derive(Default)]
pub struct Attention {
    /// The user has Xat in front. The app says it; until then nobody is looking.
    pub foreground: bool,
    /// The chat on screen.
    open_chat: Option<String>,
    /// The person in the open chat is online, as far as the channel tells us.
    contact_online: bool,
}

impl Attention {
    /// The user still has Xat in front, but its chats are gone.
    pub fn without_chat(&self) -> Self {
        Self {
            foreground: self.foreground,
            ..Default::default()
        }
    }
}

/// A message that was just read, and who wrote it.
pub type ReadMessage = (String, Option<String>);

impl AppState {
    /// The user opened this chat, or `None` if it is one of another channel. Returns whether that
    /// changes what was open here.
    pub fn open_chat(&mut self, chat: Option<&str>) -> bool {
        if self.attention.open_chat.as_deref() == chat {
            return false;
        }
        self.attention.open_chat = chat.map(Into::into);
        self.attention.contact_online = false;
        true
    }

    /// Xat came to the front, or left it. Returns whether that is a change.
    pub fn set_foreground(&mut self, foreground: bool) -> bool {
        if self.attention.foreground == foreground {
            return false;
        }
        self.attention.foreground = foreground;
        self.forget_contact_online();
        true
    }

    /// Who we want to know about: the other person in the open chat. Only in front, because
    /// a channel may tell nothing about others to who is not online.
    pub fn contact_to_follow(&self) -> Option<String> {
        self.attention.open_chat.clone().filter(|id| {
            self.attention.foreground
                && self.data.ids.kind(id) == Kind::Person
                && !self.data.people.me.contains(id)
        })
    }

    /// Someone came online or left.
    pub fn set_contact_online(&mut self, id: &str, online: bool) {
        // The same person can come under another identifier.
        let people = &self.data.people;
        let contact = self.contact_to_follow();
        if contact.is_some_and(|c| people.canonical(&c) == people.canonical(id)) {
            self.attention.contact_online = online;
        }
    }

    /// Nobody tells us about others any more, so what we knew is no longer true.
    pub fn forget_contact_online(&mut self) {
        self.attention.contact_online = false;
    }

    pub fn is_online(&self, id: &str) -> bool {
        self.attention.contact_online
            && self.status == Status::Connected
            && self.attention.open_chat.as_deref() == Some(id)
    }

    /// The user has this chat open. Returns the messages that are now read, if there was
    /// something to read and Xat is in front: behind other windows nobody sees them.
    pub fn read_chat(&mut self, id: &str) -> Option<Vec<ReadMessage>> {
        if !self.attention.foreground {
            return None;
        }
        let chat = self.data.chats.get(id).filter(|c| c.unread > 0)?;
        let unread = chat.unread as usize;
        let received = chat.messages.iter().rev();
        let read = received
            .filter(|m| !m.from_me && m.is_sent() && !m.waiting)
            .take(unread)
            .map(|m| (m.id.clone(), m.sender_id.clone()))
            .collect();
        self.data.chat_mut(id).unread = 0;
        notifications::read(self, id);
        Some(read)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/attention.rs"]
mod tests;
