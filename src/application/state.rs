//! What the apps show: the chats plus what only matters while Xat runs. Each part belongs to the
//! module that has its type.

use super::attention::Attention;
use super::clock::Clock;
use super::connection::Status;
use super::media::Transfers;
use super::notifications::Pending;
use super::opening::Opening;
use super::ports::TranscriptionStep;
use super::previews::Preview;
use super::saving::Saving;
use crate::domain::{Chats, Reaction};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq)]
pub enum Avatar {
    Loading,
    None,
    Path(String),
}

#[derive(Default)]
pub struct AppState {
    pub status: Status,
    pub data: Chats,
    pub saving: Saving,
    pub clock: Clock,
    pub attention: Attention,
    pub transfers: Transfers,
    pub opening: Opening,
    /// Chat or person -> profile picture.
    pub avatars: HashMap<String, Avatar>,
    /// Message id -> how far the text of its audio is.
    pub transcribing: HashMap<String, TranscriptionStep>,
    /// Group -> its participants, as the group knows them.
    pub members: HashMap<String, Vec<String>>,
    /// Chats whose lost media was asked for.
    pub repaired: HashSet<String>,
    /// Notifications the app has to show or remove.
    pub notifications: Pending,
    /// Message id -> our reaction that the channel has, while a new one is on its way.
    pub changing_reactions: HashMap<String, Option<Reaction>>,
    /// Link previews built for the composer, by link as written.
    pub previews: HashMap<String, Preview>,
    /// An error or a notice to show once.
    pub toast: Option<String>,
}

impl AppState {
    /// The time (Unix seconds) by the channel's clock, as far as we know it.
    pub fn now(&self) -> i64 {
        self.clock.now()
    }

    /// The channel says when it got the message `id` that we sent.
    pub fn confirm_time(&mut self, id: &str, ts: i64) {
        if !self.data.set_time(id, ts) {
            self.clock.keep_early(id, ts);
        }
    }

    /// The message we sent got its final id: use its time if it was already confirmed.
    pub fn claim_time(&mut self, id: &str) {
        if let Some(ts) = self.clock.take_early(id) {
            self.data.set_time(id, ts);
        }
    }

    /// Wipe everything of the account (used after logout).
    pub fn clear(&mut self) {
        let old = std::mem::take(self);
        *self = Self {
            status: old.status,
            data: Chats {
                ids: old.data.ids,
                dirty: true,
                ..Default::default()
            },
            saving: old.saving.clear(),
            clock: old.clock.without_messages(),
            attention: old.attention.without_chat(),
            // The notifications of its chats go away too.
            notifications: Pending {
                read: old.data.chats.keys().cloned().collect(),
                show: Vec::new(),
            },
            ..Default::default()
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{ANA, state};

    #[test]
    fn logging_out_forgets_the_account() {
        let mut st = state();
        st.status = Status::Connected;
        st.set_foreground(true);
        st.open_chat(Some(ANA));
        st.data.chat_mut(ANA);
        st.avatars
            .insert(ANA.into(), Avatar::Path("ana.jpg".into()));
        st.clear();
        assert!(st.data.chats.is_empty() && st.data.dirty && st.avatars.is_empty());
        assert_eq!(st.contact_to_follow(), None);
        assert_eq!(st.notifications.read, [ANA]);
        assert!(st.attention.foreground);
    }
}
