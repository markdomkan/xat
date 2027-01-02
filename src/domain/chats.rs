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

    /// How many of the listed chats have something unread. A hidden one cannot be opened to
    /// read it, so it does not count.
    pub fn unread_chats(&self) -> u32 {
        let chats = self.sorted_chats().into_iter();
        chats.filter(|chat| chat.unread > 0).map(|_| 1).sum()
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
mod tests {
    use super::*;
    use crate::domain::MediaKind;
    use crate::testing::{
        ANA, ANA_ALIAS, BERTA, GROUP, HIDDEN, ME, chats, media, message, mine, quote, reaction,
    };

    fn ids(st: &Chats, chat: &str) -> Vec<String> {
        let messages = st.chats[chat].messages.iter();
        messages.map(|m| m.id.clone()).collect()
    }

    // ── Messages ──────────────────────────────────────────────────────────

    #[test]
    fn messages_are_sorted_by_time() {
        let mut st = chats();
        for (id, ts) in [("b", 20), ("c", 30), ("a", 10), ("b2", 20)] {
            assert!(st.push_message(ANA, message(id, ts), false));
        }
        assert_eq!(ids(&st, ANA), ["a", "b", "b2", "c"]);
        assert_eq!(st.chats[ANA].last_ts, 30);
    }

    #[test]
    fn only_the_listed_chats_with_something_unread_are_counted() {
        let mut st = chats();
        st.push_message(ANA, message("a", 1), true);
        st.push_message(ANA, message("b", 2), true);
        st.push_message(HIDDEN, message("c", 3), true);
        assert_eq!(st.unread_chats(), 1);
    }

    #[test]
    fn a_repeated_message_is_not_added_or_counted_again() {
        let mut st = chats();
        assert!(st.push_message(ANA, message("a", 1), true));
        assert!(!st.push_message(ANA, message("a", 1), true));
        assert_eq!(ids(&st, ANA), ["a"]);
        assert_eq!(st.chats[ANA].unread, 1);
    }

    #[test]
    fn our_messages_move_to_the_time_of_the_channel() {
        let mut st = chats();
        st.push_message(ANA, mine("question", 460), false); // clock 6 minutes ahead
        st.push_message(ANA, message("answer", 110), true);
        assert_eq!(ids(&st, ANA), ["answer", "question"]);
        assert!(st.set_time("question", 100));
        assert_eq!(ids(&st, ANA), ["question", "answer"]);
        assert_eq!(st.chats[ANA].last_ts, 110);

        st.push_message(ANA, mine("late", 50), false); // clock behind
        st.set_time("late", 120);
        assert_eq!(ids(&st, ANA), ["question", "answer", "late"]);
        assert_eq!(st.chats[ANA].last_ts, 120);
        assert!(!st.set_time("answer", 1) && !st.set_time("unknown", 1));
    }

    #[test]
    fn messages_sent_in_the_same_second_keep_their_order() {
        for (a, b) in [(5, 5), (20, 20), (10, 11)] {
            let sent = || {
                let mut st = chats();
                st.push_message(ANA, mine("a", a), false);
                st.push_message(ANA, mine("b", b), false);
                st
            };
            let mut st = sent();
            st.set_time("a", 11);
            st.set_time("b", 11);
            assert_eq!(ids(&st, ANA), ["a", "b"], "confirmed, sent at {a} and {b}");

            let mut st = sent();
            st.push_message(ANA, mine("b", 11), false);
            st.push_message(ANA, mine("a", 11), false);
            assert_eq!(ids(&st, ANA), ["a", "b"], "resent, sent at {a} and {b}");
        }
    }

    #[test]
    fn a_resent_copy_corrects_the_time_of_our_messages() {
        let mut st = chats();
        st.push_message(ANA, mine("question", 460), false);
        st.push_message(ANA, message("answer", 110), false);
        st.push_message(ANA, mine("question", 0), false); // a copy without time
        assert_eq!(ids(&st, ANA), ["answer", "question"]);
        st.push_message(ANA, mine("question", 100), false);
        assert_eq!(ids(&st, ANA), ["question", "answer"]);
    }

    #[test]
    fn a_resent_copy_fills_in_missing_media() {
        let mut st = chats();
        st.push_message(
            ANA,
            Message {
                text: "📷 Photo".into(),
                ..message("a", 1)
            },
            false,
        );
        let copy = Message {
            text: "caption".into(),
            media: Some(media(MediaKind::Image)),
            ..message("a", 1)
        };
        st.push_message(ANA, copy, false);
        let m = st.message_mut(ANA, "a").unwrap();
        assert_eq!(m.text, "caption");
        assert!(m.media.is_some());
    }

    #[test]
    fn only_received_messages_count_as_unread() {
        let mut st = chats();
        st.push_message(ANA, message("a", 1), true);
        st.push_message(
            ANA,
            Message {
                from_me: true,
                ..message("b", 2)
            },
            true,
        );
        st.push_message(ANA, message("old", 0), false);
        assert_eq!(st.chats[ANA].unread, 1);
    }

    #[test]
    fn the_oldest_messages_are_dropped_past_the_limit() {
        let mut st = chats();
        for i in 0..=500 {
            st.push_message(ANA, message(&i.to_string(), i64::from(i)), false);
        }
        let ids = ids(&st, ANA);
        assert_eq!(ids.len(), 500);
        assert_eq!(ids[0], "1");
    }

    #[test]
    fn edits_and_deletions_reach_the_message() {
        let mut st = chats();
        st.push_message(
            ANA,
            Message {
                media: Some(media(MediaKind::Image)),
                ..message("a", 1)
            },
            false,
        );
        st.apply_edit(ANA, "a", "new", &[]);
        let m = st.message_mut(ANA, "a").unwrap();
        assert!(m.edited && m.text == "new");

        st.apply_deletion(ANA, "a");
        let m = st.message_mut(ANA, "a").unwrap();
        assert!(m.deleted && m.text.is_empty() && m.media.is_none());

        st.remove_message(ANA, "a");
        assert!(ids(&st, ANA).is_empty());
    }

    // ── Reactions ─────────────────────────────────────────────────────────

    fn emojis(st: &Chats) -> Vec<&str> {
        let reactions = &st.chats[ANA].messages[0].reactions;
        reactions.iter().map(|r| r.emoji.as_str()).collect()
    }

    #[test]
    fn each_person_has_one_reaction_and_the_newest_wins() {
        let mut st = chats();
        st.push_message(ANA, message("a", 1), false);
        assert!(st.react(ANA, "a", reaction(Some(ANA), "👍", 10)));
        assert!(st.react(ANA, "a", reaction(None, "👍", 10)));
        assert!(st.react(ANA, "a", reaction(Some(ANA), "😂", 20)));
        assert!(!st.react(ANA, "a", reaction(Some(ANA), "👍", 15)));
        assert_eq!(emojis(&st), ["👍", "😂"]);
        assert!(!st.react(ANA, "unknown", reaction(None, "👍", 1)));
    }

    #[test]
    fn a_reaction_waits_for_its_message() {
        let mut st = chats();
        assert!(!st.react(ANA_ALIAS, "a", reaction(Some(ANA_ALIAS), "👍", 10)));
        st.add_alias(ANA_ALIAS, ANA);
        // The same id in another chat is another message.
        st.push_message(GROUP, message("a", 1), false);
        st.push_message(ANA, message("a", 1), false);
        assert_eq!(emojis(&st), ["👍"]);
        assert!(st.chats[GROUP].messages[0].reactions.is_empty());
        assert!(st.early_reactions.is_empty());
    }

    #[test]
    fn a_reaction_finds_its_message_when_the_two_forms_of_a_contact_meet() {
        let mut st = chats();
        st.push_message(ANA, message("a", 1), false);
        st.react(ANA_ALIAS, "a", reaction(Some(ANA_ALIAS), "👍", 10));
        st.add_alias(ANA_ALIAS, ANA);
        assert_eq!(emojis(&st), ["👍"]);
        assert!(st.early_reactions.is_empty());
    }

    #[test]
    fn the_two_forms_of_a_contact_react_once() {
        let mut st = chats();
        st.push_message(ANA, message("a", 1), false);
        st.react(ANA, "a", reaction(Some(ANA_ALIAS), "👍", 10));
        st.add_alias(ANA_ALIAS, ANA);
        st.react(ANA_ALIAS, "a", reaction(Some(ANA), "😂", 20));
        assert_eq!(emojis(&st), ["😂"]);
    }

    #[test]
    fn an_old_copy_adds_reactions_but_does_not_bring_back_removed_ones() {
        let mut st = chats();
        st.push_message(ANA, message("a", 1), false);
        st.react(ANA, "a", reaction(Some(ANA), "👍", 10));
        st.react(ANA, "a", reaction(Some(ANA), "", 20));
        let copy = Message {
            reactions: vec![reaction(Some(ANA), "👍", 10), reaction(None, "🙏", 5)],
            ..message("a", 1)
        };
        st.push_message(ANA, copy, false);
        assert_eq!(emojis(&st), ["", "🙏"]);
    }

    #[test]
    fn a_readable_copy_keeps_the_reactions_and_a_deletion_removes_them() {
        let mut st = chats();
        let waiting = Message {
            waiting: true,
            ..message("a", 1)
        };
        st.push_message(ANA, waiting, false);
        st.react(ANA, "a", reaction(Some(ANA), "👍", 10));
        st.push_message(ANA, message("a", 1), false);
        assert_eq!(emojis(&st), ["👍"]);
        st.apply_deletion(ANA, "a");
        assert!(!st.react(ANA, "a", reaction(None, "👍", 20)));
        assert!(emojis(&st).is_empty());
    }

    // ── People and names ──────────────────────────────────────────────────

    #[test]
    fn the_two_forms_of_a_contact_become_one_chat() {
        let mut st = chats();
        st.push_message(ANA_ALIAS, message("b", 2), true);
        st.push_message(ANA, message("a", 1), true);
        st.set_name(ANA_ALIAS, "Ana", false);
        st.add_alias(ANA_ALIAS, ANA);

        assert!(!st.chats.contains_key(ANA_ALIAS));
        assert_eq!(ids(&st, ANA), ["a", "b"]);
        assert_eq!((st.chats[ANA].unread, st.chats[ANA].last_ts), (2, 2));
        assert_eq!(st.display_name(ANA), "Ana");
        assert_eq!(st.people.alias_of(ANA).as_deref(), Some(ANA_ALIAS));

        // Later messages under the old form go to the same chat.
        st.push_message(ANA_ALIAS, message("c", 3), false);
        assert_eq!(ids(&st, ANA), ["a", "b", "c"]);
    }

    #[test]
    fn a_push_name_does_not_replace_the_contact_name() {
        let mut st = chats();
        st.set_name(ANA, "Ana from work", true);
        st.set_name(ANA, "ana 🌸", false);
        st.set_name(ANA, "  ", true);
        assert_eq!(st.display_name(ANA), "Ana from work");
    }

    #[test]
    fn masked_numbers_are_never_shown_as_names() {
        let mut st = chats();
        st.chat_mut(ANA).name = Some("+34∙∙∙∙∙∙∙01".into());
        assert_eq!(st.display_name(ANA), "+34600000001");
    }

    #[test]
    fn groups_show_their_subject() {
        let mut st = chats();
        st.chat_mut(GROUP).name = Some("Family".into());
        st.set_name(GROUP, "other", true);
        assert_eq!(st.display_name(GROUP), "Family");
    }

    #[test]
    fn chats_are_sorted_by_activity_without_the_hidden_ones() {
        let mut st = chats();
        for (id, ts) in [(ANA, 1), (GROUP, 9), (HIDDEN, 10)] {
            st.push_message(id, message("m", ts), false);
        }
        let ids: Vec<_> = st.sorted_chats().iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, [GROUP, ANA]);
    }

    /// A message of the other person, sent at `ts`.
    fn received(st: &mut Chats, id: &str, ts: i64) {
        st.push_message(ANA, message(id, ts), true);
    }

    #[test]
    fn what_another_device_read_is_read_here_but_not_what_came_after() {
        let mut st = chats();
        for (ts, id) in ["a", "b", "c"].iter().enumerate() {
            received(&mut st, id, ts as i64);
        }
        assert!(st.read_on_another_device(&["b".into()]).is_empty());
        assert_eq!(st.chats[ANA].unread, 1);
        // An older receipt that comes late does not bring anything back.
        st.read_on_another_device(&["a".into()]);
        assert_eq!(st.chats[ANA].unread, 1);
        assert_eq!(st.read_on_another_device(&["c".into()]), [ANA]);
        assert_eq!(st.chats[ANA].unread, 0);
        received(&mut st, "d", 3);
        assert_eq!(st.chats[ANA].unread, 1);
    }

    #[test]
    fn a_receipt_can_arrive_before_its_message() {
        let mut st = chats();
        received(&mut st, "a", 1);
        st.read_on_another_device(&["b".into()]);
        assert_eq!(st.chats[ANA].unread, 1);
        received(&mut st, "b", 2);
        assert_eq!(st.chats[ANA].unread, 0);
        received(&mut st, "c", 3);
        assert_eq!(st.chats[ANA].unread, 1);
    }

    #[test]
    fn a_chat_marked_as_read_keeps_the_newer_messages_unread() {
        let mut st = chats();
        received(&mut st, "a", 10);
        received(&mut st, "c", 30);
        assert!(!st.marked_read_on_another_device(ANA, 20));
        assert_eq!(st.chats[ANA].unread, 1);
        // Downloaded later, but older than what was read.
        received(&mut st, "b", 15);
        assert_eq!(st.chats[ANA].unread, 1);
        assert!(st.marked_read_on_another_device(ANA, 30));
        assert_eq!(st.chats[ANA].unread, 0);
    }

    #[test]
    fn a_deleted_message_does_not_come_back_with_a_copy() {
        let mut st = chats();
        let waiting = Message {
            waiting: true,
            ..message("a", 1)
        };
        st.push_message(ANA, waiting, false);
        st.apply_deletion(ANA, "a");
        let copy = Message {
            media: Some(media(MediaKind::Image)),
            quote: Some(quote(ANA, "hi")),
            ..message("a", 1)
        };
        st.push_message(ANA, copy, false);
        let m = st.message(ANA, "a").unwrap();
        assert!(m.deleted && m.text.is_empty() && m.media.is_none() && m.quote.is_none());
    }

    #[test]
    fn a_quote_has_an_author_even_without_the_original() {
        let mut st = chats();
        st.people.me = vec![ME.into()];
        st.set_name(ANA, "Ana", true);
        let author = |st: &Chats, chat, sender| st.quoted_author(chat, &quote(sender, "hi"));
        let other = |id: &str, name: &str| Author::Other {
            id: Some(id.into()),
            name: name.into(),
        };
        assert_eq!(author(&st, GROUP, ME), Author::Me);
        assert_eq!(author(&st, GROUP, ANA), other(ANA, "Ana"));
        assert_eq!(author(&st, GROUP, BERTA), other(BERTA, "+34600000002"));
        // In a chat with one person there is nobody else.
        assert_eq!(author(&st, ANA, ANA_ALIAS), other(ANA, "Ana"));
    }
}
