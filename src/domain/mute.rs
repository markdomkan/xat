//! Which chats are silenced. Chosen on any device of the account.

use super::chats::Chats;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mute {
    /// Unix seconds: the chat is silent until then. In the past when it is not muted.
    pub until: i64,
    /// When the user chose it, in milliseconds.
    pub changed: i64,
}

impl Mute {
    pub const OFF: i64 = 0;
    pub const FOREVER: i64 = i64::MAX;
}

impl Chats {
    /// The user muted or unmuted a chat, which may have no messages here yet. The changes can
    /// arrive in any order: the newest one wins.
    pub fn set_mute(&mut self, chat: &str, mute: Mute) {
        let chat = self.people.canonical(chat);
        if self
            .mutes
            .get(&chat)
            .is_none_or(|old| old.changed < mute.changed)
        {
            self.mutes.insert(chat, mute);
            self.dirty = true;
        }
    }

    pub fn is_muted(&self, chat: &str, now: i64) -> bool {
        self.mutes
            .get(&self.people.canonical(chat))
            .is_some_and(|mute| mute.until > now)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/domain/mute.rs"]
mod tests;
