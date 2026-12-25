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
mod tests {
    use super::*;
    use crate::testing::{ANA, ANA_ALIAS};

    fn mute(until: i64, changed: i64) -> Mute {
        Mute { until, changed }
    }

    #[test]
    fn a_mute_ends_at_its_time() {
        let mut st = Chats::default();
        assert!(!st.is_muted(ANA, 10));
        st.set_mute(ANA, mute(20, 1));
        assert!(st.is_muted(ANA, 19));
        assert!(!st.is_muted(ANA, 20));
        assert!(st.chats.is_empty());
    }

    #[test]
    fn an_old_change_does_not_undo_a_newer_one() {
        let mut st = Chats::default();
        st.set_mute(ANA, mute(Mute::OFF, 2));
        st.set_mute(ANA, mute(Mute::FOREVER, 1));
        assert!(!st.is_muted(ANA, 10));
        st.set_mute(ANA, mute(Mute::FOREVER, 3));
        assert!(st.is_muted(ANA, 10));
    }

    #[test]
    fn a_contact_stays_muted_when_its_number_is_known() {
        let mut st = Chats::default();
        st.set_mute(ANA_ALIAS, mute(Mute::FOREVER, 1));
        st.add_alias(ANA_ALIAS, ANA);
        assert!(st.is_muted(ANA, 10));
        assert!(st.is_muted(ANA_ALIAS, 10));
    }
}
