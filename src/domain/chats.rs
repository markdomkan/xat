//! The chats of an account and the rules to keep them in order.

mod naming;
mod reactions;
mod reads;

use super::chat::Chat;
use super::chat_map::ChatMap;
use super::ids::{Ids, Kind};
use super::message::Message;
use super::mute::Mute;
use super::people::People;
use std::collections::{HashMap, VecDeque};

pub use naming::Author;
pub use reactions::EarlyReaction;
pub use reads::UnsentRead;

/// Every chat, and what is known about the people in them. How people are called is in `naming`.
#[derive(Default)]
pub struct Chats {
    pub chats: ChatMap,
    pub people: People,
    /// Id -> what the user last chose about silencing that chat.
    pub mutes: HashMap<String, Mute>,
    /// `mutes` has the ones from before this device was linked, or before Xat stored them.
    pub mutes_synced: bool,
    /// Ids of the messages read on another device. A receipt can arrive before its message.
    pub read_elsewhere: VecDeque<String>,
    /// Read here while the channel could not be told. Sent on the next connection.
    pub unsent_reads: Vec<UnsentRead>,
    /// A reaction can arrive before its message, for one when the history is still on its way.
    pub early_reactions: VecDeque<EarlyReaction>,
    /// How to read the identifiers of the channel these chats are from.
    pub ids: &'static dyn Ids,
    /// Changed since the last save.
    pub dirty: bool,
}

impl Chats {
    /// Everything is saved now.
    pub fn saved(&mut self) {
        self.chats.saved();
        self.dirty = false;
    }

    pub fn is_group(&self, id: &str) -> bool {
        self.ids.kind(id) == Kind::Group
    }

    pub fn chat_mut(&mut self, id: &str) -> &mut Chat {
        self.dirty = true;
        self.chats.entry(id)
    }

    /// Chats sorted by most recent activity.
    pub fn sorted_chats(&self) -> Vec<&Chat> {
        let shown = |c: &&Chat| self.ids.kind(&c.id) != Kind::Hidden;
        let mut chats: Vec<&Chat> = self.chats.values().filter(shown).collect();
        chats.sort_by_key(|c| std::cmp::Reverse(c.last_ts));
        chats
    }

    /// `alias` and `id` are the same person. What was under the alias moves to the other one.
    pub fn add_alias(&mut self, alias: &str, id: &str) {
        if self
            .people
            .aliases
            .get(alias)
            .is_some_and(|known| known == id)
        {
            return;
        }
        self.people
            .aliases
            .insert(alias.to_string(), id.to_string());
        if let Some(old) = self.chats.remove(alias) {
            self.chats.entry(id).absorb(old);
        }
        if let Some(mute) = self.mutes.remove(alias) {
            self.set_mute(id, mute);
        }
        self.apply_early_reactions();
        if let Some(name) = self.people.names.get(alias).cloned() {
            self.people.names.entry(id.to_string()).or_insert(name);
        }
        self.dirty = true;
    }

    /// Adds a message, or completes the one with the same id. Returns true if it was new.
    pub fn push_message(&mut self, chat: &str, mut message: Message, count_unread: bool) -> bool {
        let chat_id = self.people.canonical(chat);
        self.dirty = true;
        let has_receipt = !message.from_me && self.read_elsewhere.contains(&message.id);
        let chat = self.chats.entry(&chat_id);
        let is_news =
            count_unread && !message.from_me && !has_receipt && message.ts >= chat.read_until;
        if let Some(index) = chat.position(&message.id) {
            chat.receive_copy(index, message, is_news, &self.people);
            return false;
        }
        reactions::take_early(
            &mut self.early_reactions,
            &chat_id,
            &mut message,
            &self.people,
        );
        chat.unread += u32::from(is_news);
        let id = message.id.clone();
        chat.insert(message);
        if has_receipt && let Some(index) = chat.position(&id) {
            chat.read_through(index);
        }
        chat.drop_oldest();
        true
    }

    /// Time of the last message of a chat.
    pub fn newest_ts(&self, chat: &str) -> Option<i64> {
        let chat = self.chats.get(&self.people.canonical(chat))?;
        chat.messages.last().map(|m| m.ts)
    }

    /// Set when the channel got a message of ours. Returns false if there is no such message.
    pub fn set_time(&mut self, id: &str, ts: i64) -> bool {
        let Some((chat, index)) = self.locate(|m| m.from_me && m.id == id).into_iter().next()
        else {
            return false;
        };
        // They are confirmed in the order they were sent.
        self.chats.entry(&chat).move_to(index, ts, true);
        self.dirty = true;
        true
    }

    /// The newest message of each chat that fits, for the chats that have one.
    fn locate(&self, fits: impl Fn(&Message) -> bool) -> Vec<(String, usize)> {
        self.chats
            .iter()
            .filter_map(|(id, chat)| Some((id.clone(), chat.messages.iter().rposition(&fits)?)))
            .collect()
    }

    /// The readable copy of a message has nothing to show: remove its "waiting" notice, if any.
    pub fn drop_waiting(&mut self, chat: &str, id: &str) {
        let chat = self.people.canonical(chat);
        let Some(chat) = self.chats.get_mut(&chat) else {
            return;
        };
        let Some(index) = chat.position(id).filter(|&i| chat.messages[i].waiting) else {
            return;
        };
        if !chat.messages.remove(index).from_me {
            chat.unread = chat.unread.saturating_sub(1);
        }
        self.dirty = true;
    }

    /// Someone changed the text of their message, or the user did here.
    pub fn apply_edit(&mut self, chat: &str, id: &str, text: &str, mentions: &[String]) {
        let chat = self.people.canonical(chat);
        if let Some(m) = self.message_mut(&chat, id) {
            m.text = text.to_string();
            m.mentions = mentions.to_vec();
            m.edited = true;
            self.dirty = true;
        }
    }

    /// Mark a message as deleted for everyone.
    pub fn apply_deletion(&mut self, chat: &str, id: &str) {
        let chat = self.people.canonical(chat);
        if let Some(m) = self.message_mut(&chat, id) {
            m.delete();
            self.dirty = true;
        }
    }

    /// Remove a message from the local history ("delete for me").
    pub fn remove_message(&mut self, chat: &str, id: &str) {
        if let Some(c) = self.chats.get_mut(chat) {
            c.messages.retain(|m| m.id != id);
            self.dirty = true;
        }
    }

    pub fn message(&self, chat: &str, id: &str) -> Option<&Message> {
        self.chats.get(chat)?.message(id)
    }

    pub fn message_mut(&mut self, chat: &str, id: &str) -> Option<&mut Message> {
        self.chats.get_mut(chat)?.message_mut(id)
    }

    /// What is said in the audio of a message.
    pub fn set_transcript(&mut self, chat: &str, id: &str, text: String) {
        let message = self.message_mut(chat, id);
        if let Some(media) = message.and_then(|m| m.media.as_mut()) {
            media.transcript = Some(text);
            self.dirty = true;
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/domain/chats.rs"]
mod tests;
