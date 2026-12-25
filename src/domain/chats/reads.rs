//! Which messages are read, here and on the other devices of the account.

use super::Chats;

/// Read receipts remembered in each direction.
const MAX_READS: usize = 1000;

/// A message read here that the channel has not been told about yet.
#[derive(Debug, Clone, PartialEq)]
pub struct UnsentRead {
    pub chat: String,
    pub id: String,
    /// Who wrote it, in groups.
    pub sender: Option<String>,
}

impl Chats {
    /// Another device of the account has read these messages. Returns the chats where that
    /// leaves nothing unread.
    pub fn read_on_another_device(&mut self, ids: &[String]) -> Vec<String> {
        for id in ids {
            if !self.read_elsewhere.contains(id) {
                self.read_elsewhere.push_back(id.clone());
                self.dirty = true;
            }
        }
        let excess = self.read_elsewhere.len().saturating_sub(MAX_READS);
        self.read_elsewhere.drain(..excess);
        let mut done = Vec::new();
        for (id, index) in self.locate(|m| !m.from_me && ids.contains(&m.id)) {
            let chat = self.chats.entry(&id);
            let before = chat.unread;
            chat.read_through(index);
            self.dirty |= chat.unread != before;
            if before > 0 && chat.unread == 0 {
                done.push(id);
            }
        }
        done
    }

    /// Another device marked the chat as read, up to the message of the time `until`.
    /// Returns whether that leaves nothing unread.
    pub fn marked_read_on_another_device(&mut self, chat: &str, until: i64) -> bool {
        let chat = self.people.canonical(chat);
        let Some(chat) = self.chats.get_mut(&chat) else {
            return false;
        };
        if until > chat.read_until {
            chat.read_until = until;
            self.dirty = true;
        }
        let before = chat.unread;
        if let Some(index) = chat.messages.iter().rposition(|m| m.ts <= until) {
            chat.read_through(index);
        }
        self.dirty |= chat.unread != before;
        before > 0 && chat.unread == 0
    }

    /// Keep the messages whose read receipt could not be sent.
    pub fn keep_unsent_reads(&mut self, reads: Vec<UnsentRead>) {
        if reads.is_empty() {
            return;
        }
        for read in reads {
            if !self.unsent_reads.contains(&read) {
                self.unsent_reads.push(read);
            }
        }
        let excess = self.unsent_reads.len().saturating_sub(MAX_READS);
        self.unsent_reads.drain(..excess);
        self.dirty = true;
    }
}
