//! A conversation, with its messages in order.

use super::message::Message;
use super::people::People;

/// Maximum messages kept per chat, so they stay small in memory and on disk.
const MAX_MESSAGES: usize = 500;

#[derive(Debug, Clone, Default)]
pub struct Chat {
    pub id: String,
    pub name: Option<String>,
    pub messages: Vec<Message>,
    pub unread: u32,
    /// Unix seconds of the last activity, used for sorting.
    pub last_ts: i64,
    /// Another device marked the chat as read up to this time (Unix seconds).
    pub read_until: i64,
    pub completed: Completed,
}

/// What older versions of Xat did not store and was already asked for again, once.
#[derive(Debug, Clone, Copy, Default)]
pub struct Completed {
    pub quotes: bool,
    pub links: bool,
    /// The times of our own messages: older versions used the computer's clock.
    pub times: bool,
    pub reactions: bool,
    pub mentions: bool,
}

impl Chat {
    pub fn message(&self, id: &str) -> Option<&Message> {
        self.position(id).map(|index| &self.messages[index])
    }

    pub fn message_mut(&mut self, id: &str) -> Option<&mut Message> {
        self.position(id).map(|index| &mut self.messages[index])
    }

    pub(super) fn position(&self, id: &str) -> Option<usize> {
        self.messages.iter().rposition(|m| m.id == id)
    }

    /// Put a new message at its time.
    pub(super) fn insert(&mut self, message: Message) {
        self.last_ts = self.last_ts.max(message.ts);
        let index = self.messages.partition_point(|m| m.ts <= message.ts);
        self.messages.insert(index, message);
    }

    pub(super) fn drop_oldest(&mut self) {
        let excess = self.messages.len().saturating_sub(MAX_MESSAGES);
        self.messages.drain(..excess);
    }

    /// Another copy of the message at `index` arrived. `is_news` if it would be unread.
    pub(super) fn receive_copy(
        &mut self,
        index: usize,
        copy: Message,
        is_news: bool,
        people: &People,
    ) {
        let existing = &mut self.messages[index];
        if existing.waiting && !copy.waiting {
            // If the chat was opened while the message could not be read, it is unread again.
            if is_news && self.unread == 0 {
                self.unread = 1;
            }
            existing.become_readable(copy, people);
            return;
        }
        let real_time = (copy.from_me && copy.ts > 0 && copy.ts != existing.ts).then_some(copy.ts);
        existing.fill_in(copy, people);
        if let Some(ts) = real_time {
            // Copies come from the newest to the oldest.
            self.move_to(index, ts, false);
        }
    }

    /// The message at `index` was read, and with it everything before it: only what came after
    /// can still be unread.
    pub(super) fn read_through(&mut self, index: usize) {
        let after = self.messages[index + 1..].iter().filter(|m| !m.from_me);
        self.unread = self.unread.min(after.count() as u32);
    }

    /// Put a message at its real time. `last` tells where it goes among the messages of the
    /// same second.
    pub(super) fn move_to(&mut self, index: usize, ts: i64, last: bool) {
        let mut message = self.messages.remove(index);
        let index = self
            .messages
            .partition_point(|m| m.ts < ts || (last && m.ts == ts));
        if self.last_ts == message.ts {
            // It was the last activity, maybe with a time that is still to come.
            self.last_ts = self.messages.last().map_or(ts, |m| m.ts);
        }
        self.last_ts = self.last_ts.max(ts);
        message.ts = ts;
        self.messages.insert(index, message);
    }

    /// Put the messages of another chat of the same person here.
    pub(super) fn absorb(&mut self, other: Chat) {
        for message in other.messages {
            self.insert(message);
        }
        self.unread += other.unread;
        self.last_ts = self.last_ts.max(other.last_ts);
        if self.name.is_none() {
            self.name = other.name;
        }
    }
}
