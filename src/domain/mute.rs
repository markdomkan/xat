//! Which chats are silenced. Chosen on any device of the account.

use super::chats::Chats;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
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
    pub fn set_mute(&mut self, jid: &str, mute: Mute) {
        let jid = self.canonical(jid);
        if self
            .mutes
            .get(&jid)
            .is_none_or(|old| old.changed < mute.changed)
        {
            self.mutes.insert(jid, mute);
            self.dirty = true;
        }
    }

    pub fn is_muted(&self, jid: &str, now: i64) -> bool {
        self.mutes
            .get(&self.canonical(jid))
            .is_some_and(|mute| mute.until > now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANA: &str = "34600000001@s.whatsapp.net";
    const ANA_LID: &str = "111@lid";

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
        st.set_mute(ANA_LID, mute(Mute::FOREVER, 1));
        st.add_lid_mapping(ANA_LID, ANA);
        assert!(st.is_muted(ANA, 10));
        assert!(st.is_muted(ANA_LID, 10));
    }
}
