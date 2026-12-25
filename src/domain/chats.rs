//! The chats and the rules to keep them in order.

use super::chat_map::ChatMap;
use super::ids::{Ids, Kind};
use super::mention::{Mention, decode};
use super::message::{Msg, is_media_placeholder};
use super::mute::Mute;
use super::reaction::Reaction;
use crate::texts::{TextKey, localized};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{HashMap, VecDeque};

/// Maximum messages kept per chat (keeps memory and the JSON file small).
const MAX_MESSAGES_PER_CHAT: usize = 500;
/// Read receipts remembered in each direction, to keep the JSON file small.
const MAX_READS: usize = 1000;
/// Reactions kept for messages that are not here yet.
const MAX_EARLY_REACTIONS: usize = 1000;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Chat {
    pub jid: String,
    pub name: Option<String>,
    /// Saved apart, one by one.
    #[serde(default, skip_serializing)]
    pub messages: Vec<Msg>,
    pub unread: u32,
    /// Unix seconds of the last activity, used for sorting.
    pub last_ts: i64,
    /// Recent history was re-requested once to pick up reply quotes that
    /// older versions did not store.
    #[serde(default)]
    pub quotes_synced: bool,
    /// Same, for link previews.
    #[serde(default)]
    pub links_synced: bool,
    /// Same, for the times of our own messages: older versions used the computer's clock.
    #[serde(default)]
    pub times_synced: bool,
    /// Same, for reactions.
    #[serde(default)]
    pub reactions_synced: bool,
    /// Same, for mentions.
    #[serde(default)]
    pub mentions_synced: bool,
    /// Another device marked the chat as read up to this time (Unix seconds).
    #[serde(default)]
    pub read_until: i64,
}

/// A message read here that WhatsApp has not been told about yet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnsentRead {
    pub chat: String,
    pub id: String,
    /// Who wrote it, in groups.
    pub sender: Option<String>,
}

impl Chat {
    /// The message at `index` was read, and with it everything before it: only what came after
    /// can still be unread.
    fn read_through(&mut self, index: usize) {
        let after = self.messages[index + 1..].iter().filter(|m| !m.from_me);
        self.unread = self.unread.min(after.count() as u32);
    }
}

impl Chat {
    /// Put a message at its real time. `last` tells where it goes among the messages of the
    /// same second.
    fn move_to(&mut self, index: usize, ts: i64, last: bool) {
        let mut msg = self.messages.remove(index);
        let pos = self
            .messages
            .partition_point(|m| m.ts < ts || (last && m.ts == ts));
        if self.last_ts == msg.ts {
            // It was the last activity, maybe with a time that is still to come.
            self.last_ts = self.messages.last().map_or(ts, |m| m.ts);
        }
        self.last_ts = self.last_ts.max(ts);
        msg.ts = ts;
        self.messages.insert(pos, msg);
    }
}

/// A reaction to a message that has not arrived yet.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EarlyReaction {
    chat: String,
    id: String,
    reaction: Reaction,
}

/// Every chat and the names of the people in them.
#[derive(Default, Serialize, Deserialize)]
pub struct Chats {
    /// Saved apart, one by one.
    #[serde(default, skip_serializing)]
    pub chats: ChatMap,
    /// jid -> best known name (address book name or push name).
    pub names: HashMap<String, String>,
    /// Another identifier of a person -> the one their chat is under. The name in the file is
    /// from when Xat only had WhatsApp.
    #[serde(rename = "lid_to_pn")]
    pub aliases: HashMap<String, String>,
    /// Our own identifiers, to tell our quoted messages apart. Replies name us by the first one.
    #[serde(default)]
    pub me: Vec<String>,
    /// jid -> what the user last chose about silencing that chat.
    #[serde(default)]
    pub mutes: HashMap<String, Mute>,
    /// `mutes` has the ones from before this device was linked, or before Xat stored them.
    #[serde(default)]
    pub mutes_synced: bool,
    /// Ids of the messages read on another device. A receipt can arrive before its message.
    #[serde(default)]
    pub read_elsewhere: VecDeque<String>,
    /// Read here while WhatsApp could not be told. Sent on the next connection.
    #[serde(default)]
    pub unsent_reads: Vec<UnsentRead>,
    /// A reaction can arrive before its message, for one when the history is still on its way.
    #[serde(default)]
    pub early_reactions: VecDeque<EarlyReaction>,
    /// How to read the identifiers of the channel these chats are from.
    #[serde(skip)]
    pub ids: &'static dyn Ids,
    /// Changed since the last save.
    #[serde(skip)]
    pub dirty: bool,
}

impl Chats {
    /// Everything is saved now.
    pub fn saved(&mut self) {
        self.chats.saved();
        self.dirty = false;
    }

    /// The identifier the chat of this person is under, so they do not show up as two separate
    /// chats.
    pub fn canonical(&self, jid: &str) -> String {
        canonical(&self.aliases, jid)
    }

    /// The other identifier of a person, when known.
    pub fn alias_of(&self, jid: &str) -> Option<String> {
        self.aliases
            .iter()
            .find(|(_, id)| id.as_str() == jid)
            .map(|(alias, _)| alias.clone())
    }

    /// `alias` and `id` are the same person. What was under the alias moves to the other one.
    pub fn add_alias(&mut self, alias: &str, id: &str) {
        if self.aliases.get(alias).is_some_and(|known| known == id) {
            return;
        }
        self.aliases.insert(alias.to_string(), id.to_string());
        if let Some(old) = self.chats.remove(alias) {
            let chat = self.chat_mut(id);
            for m in old.messages {
                insert_sorted(&mut chat.messages, m);
            }
            chat.unread += old.unread;
            chat.last_ts = chat.last_ts.max(old.last_ts);
            if chat.name.is_none() {
                chat.name = old.name;
            }
        }
        if let Some(mute) = self.mutes.remove(alias) {
            self.set_mute(id, mute);
        }
        self.apply_early_reactions();
        if let Some(name) = self.names.get(alias).cloned() {
            self.names.entry(id.to_string()).or_insert(name);
        }
        self.dirty = true;
    }

    pub fn is_group(&self, jid: &str) -> bool {
        self.ids.kind(jid) == Kind::Group
    }

    pub fn set_name(&mut self, jid: &str, name: &str, overwrite: bool) {
        if name.trim().is_empty() {
            return;
        }
        let jid = self.canonical(jid);
        if overwrite || !self.names.contains_key(&jid) {
            self.names.insert(jid, name.to_string());
            self.dirty = true;
        }
    }

    pub fn chat_mut(&mut self, jid: &str) -> &mut Chat {
        self.dirty = true;
        self.chats.entry(jid)
    }

    /// Adds a message (deduplicated by id). Returns true if it was new.
    pub fn push_message(&mut self, chat_jid: &str, mut msg: Msg, count_unread: bool) -> bool {
        let chat_jid = self.canonical(chat_jid);
        self.dirty = true;
        let chat = self.chats.entry(&chat_jid);
        let receipt = self.read_elsewhere.contains(&msg.id);
        let read = receipt || msg.ts < chat.read_until;
        if let Some(existing) = chat.messages.iter_mut().rev().find(|m| m.id == msg.id) {
            if existing.waiting && !msg.waiting {
                // The readable copy of a message that could not be decrypted. If the chat was
                // opened in the meantime, it is unread again.
                if count_unread && !msg.from_me && !read && chat.unread == 0 {
                    chat.unread = 1;
                }
                let reactions = std::mem::take(&mut existing.reactions);
                *existing = msg;
                for r in reactions {
                    add_reaction(existing, r, &self.aliases);
                }
                return false;
            }
            // Keep a downloaded file if we already had one.
            let mut changed = false;
            let real_time = (msg.from_me && msg.ts > 0 && msg.ts != existing.ts).then_some(msg.ts);
            if existing.quote.is_none() && msg.quote.is_some() {
                existing.quote = msg.quote.clone();
                changed = true;
            }
            if existing.link.is_none() && msg.link.is_some() {
                existing.link = msg.link.clone();
                changed = true;
            }
            if existing.mentions.is_empty() && !msg.mentions.is_empty() && !existing.edited {
                existing.mentions = msg.mentions.clone();
                changed = true;
            }
            for r in msg.reactions {
                changed |= add_reaction(existing, r, &self.aliases);
            }
            if existing.media.is_none() && msg.media.is_some() {
                // Messages saved by early versions only kept a text placeholder ("🎤 Voice message…");
                // a re-sent copy brings the real media and caption.
                if is_media_placeholder(&existing.text) {
                    existing.text = msg.text;
                }
                existing.media = msg.media;
                changed = true;
            }
            if let Some(ts) = real_time
                && let Some(index) = chat.messages.iter().rposition(|m| m.id == msg.id)
            {
                // Copies come from the newest to the oldest.
                chat.move_to(index, ts, false);
                changed = true;
            }
            if changed {
                self.dirty = true;
            }
            return false;
        }
        let aliases = &self.aliases;
        self.early_reactions.retain(|early| {
            let for_this = early.id == msg.id && canonical(aliases, &early.chat) == chat_jid;
            if for_this {
                add_reaction(&mut msg, early.reaction.clone(), aliases);
            }
            !for_this
        });
        chat.last_ts = chat.last_ts.max(msg.ts);
        if count_unread && !msg.from_me && !read {
            chat.unread += 1;
        }
        let id = (receipt && !msg.from_me).then(|| msg.id.clone());
        insert_sorted(&mut chat.messages, msg);
        if let Some(id) = id
            && let Some(index) = chat.messages.iter().rposition(|m| m.id == id)
        {
            chat.read_through(index);
        }
        if chat.messages.len() > MAX_MESSAGES_PER_CHAT {
            let excess = chat.messages.len() - MAX_MESSAGES_PER_CHAT;
            chat.messages.drain(..excess);
        }
        true
    }

    /// Another device of the account has read these messages. Returns the chats where that
    /// leaves nothing unread.
    pub fn read_on_another_device(&mut self, ids: &[String]) -> Vec<String> {
        for id in ids {
            if !self.read_elsewhere.contains(id) {
                self.read_elsewhere.push_back(id.clone());
                self.dirty = true;
            }
        }
        while self.read_elsewhere.len() > MAX_READS {
            self.read_elsewhere.pop_front();
        }
        let mut done = Vec::new();
        let is_it = |m: &Msg| !m.from_me && ids.contains(&m.id);
        let newest = self.chats.iter().filter_map(|(jid, chat)| {
            let index = chat.messages.iter().rposition(is_it)?;
            Some((jid.clone(), index))
        });
        for (jid, index) in newest.collect::<Vec<_>>() {
            let chat = self.chats.entry(&jid);
            let before = chat.unread;
            chat.read_through(index);
            if chat.unread != before {
                self.dirty = true;
                if chat.unread == 0 {
                    done.push(jid);
                }
            }
        }
        done
    }

    /// Another device marked the chat as read, up to the message of the time `until`.
    /// Returns whether that leaves nothing unread.
    pub fn marked_read_on_another_device(&mut self, jid: &str, until: i64) -> bool {
        let jid = self.canonical(jid);
        let Some(chat) = self.chats.get_mut(&jid) else {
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

    /// Time of the last message of a chat.
    pub fn newest_ts(&self, chat: &str) -> Option<i64> {
        let chat = self.chats.get(&self.canonical(chat))?;
        chat.messages.last().map(|m| m.ts)
    }

    /// Set when WhatsApp got a message of ours. Returns false if there is no such message.
    pub fn set_time(&mut self, id: &str, ts: i64) -> bool {
        let is_it = |m: &Msg| m.from_me && m.id == id;
        let mut chats = self.chats.iter();
        let found = chats.find_map(|(jid, chat)| {
            let index = chat.messages.iter().rposition(is_it)?;
            Some((jid.clone(), index))
        });
        let Some((jid, index)) = found else {
            return false;
        };
        // WhatsApp confirms them in the order they were sent.
        self.chats.entry(&jid).move_to(index, ts, true);
        self.dirty = true;
        true
    }

    /// The readable copy of a message has nothing to show: remove its "waiting" notice, if any.
    pub fn drop_waiting(&mut self, chat: &str, id: &str) {
        let chat = self.canonical(chat);
        let Some(chat) = self.chats.get_mut(&chat) else {
            return;
        };
        let Some(pos) = chat.messages.iter().rposition(|m| m.id == id && m.waiting) else {
            return;
        };
        if !chat.messages.remove(pos).from_me {
            chat.unread = chat.unread.saturating_sub(1);
        }
        self.dirty = true;
    }

    /// Apply an edit received from the network (or made locally).
    pub fn apply_edit(&mut self, chat: &str, id: &str, text: &str, mentions: &[String]) {
        let chat = self.canonical(chat);
        if let Some(m) = self.find_msg_mut(&chat, id) {
            m.text = text.to_string();
            m.mentions = mentions.to_vec();
            m.edited = true;
            self.dirty = true;
        }
    }

    /// Someone reacted to a message, or removed their reaction (empty emoji). Returns whether
    /// that changed a message: a reaction to one that is not here yet waits for it.
    pub fn react(&mut self, chat: &str, id: &str, reaction: Reaction) -> bool {
        let chat = self.canonical(chat);
        let messages = self.chats.get_mut(&chat).map(|c| &mut c.messages);
        let Some(m) = messages.and_then(|all| all.iter_mut().rev().find(|m| m.id == id)) else {
            self.early_reactions.push_back(EarlyReaction {
                chat,
                id: id.to_string(),
                reaction,
            });
            if self.early_reactions.len() > MAX_EARLY_REACTIONS {
                self.early_reactions.pop_front();
            }
            self.dirty = true;
            return false;
        };
        let changed = add_reaction(m, reaction, &self.aliases);
        self.dirty |= changed;
        changed
    }

    /// For reactions whose message was here under the other form of its chat.
    fn apply_early_reactions(&mut self) {
        for early in std::mem::take(&mut self.early_reactions) {
            self.react(&early.chat, &early.id, early.reaction);
        }
    }

    /// Mark a message as deleted for everyone.
    pub fn apply_revoke(&mut self, chat: &str, id: &str) {
        let chat = self.canonical(chat);
        if let Some(m) = self.find_msg_mut(&chat, id) {
            m.deleted = true;
            m.text.clear();
            m.mentions.clear();
            m.media = None;
            m.reactions.clear();
            self.dirty = true;
        }
    }

    /// What is said in the audio of a message.
    pub fn set_transcript(&mut self, chat: &str, id: &str, text: String) {
        let message = self.find_msg_mut(chat, id);
        if let Some(media) = message.and_then(|m| m.media.as_mut()) {
            media.transcript = Some(text);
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

    pub fn find_msg(&self, chat: &str, id: &str) -> Option<&Msg> {
        let messages = &self.chats.get(chat)?.messages;
        messages.iter().rev().find(|m| m.id == id)
    }

    pub fn find_msg_mut(&mut self, chat: &str, id: &str) -> Option<&mut Msg> {
        self.chats
            .get_mut(chat)?
            .messages
            .iter_mut()
            .rev()
            .find(|m| m.id == id)
    }

    /// Groups: the group subject. 1:1 chats: the contact name first, because the
    /// conversation name from history sync can be a masked number placeholder.
    pub fn display_name(&self, jid: &str) -> String {
        let chat_name = self
            .chats
            .get(jid)
            .and_then(|c| c.name.as_ref())
            .filter(|n| !n.is_empty() && !is_masked_number(n));
        let contact_name = self.names.get(jid).filter(|n| !is_masked_number(n));
        let best = if self.is_group(jid) {
            chat_name.or(contact_name)
        } else {
            contact_name.or(chat_name)
        };
        best.cloned().unwrap_or_else(|| self.ids.label(jid))
    }

    /// Whether this jid is one of ours, in either of its forms.
    pub fn is_me(&self, jid: &str) -> bool {
        let jid = self.canonical(jid);
        self.me.iter().any(|m| self.canonical(m) == jid)
    }

    /// The people tagged in a text, with the name to show for each.
    pub fn mentioned(&self, jids: &[String]) -> Vec<Mention> {
        jids.iter()
            .map(|jid| {
                let person = self.canonical(jid);
                let name = match self.names.get(&person) {
                    None if self.is_me(&person) => localized(TextKey::You),
                    _ => self.display_name(&person),
                };
                Mention {
                    jid: jid.clone(),
                    tag: self.ids.tag(jid).to_string(),
                    name,
                }
            })
            .collect()
    }

    /// A text with the names of the people it mentions.
    pub fn readable(&self, text: &str, mentions: &[String]) -> String {
        decode(text, &self.mentioned(mentions))
    }

    /// The message as it is shown: with names in place of the numbers of the mentions.
    pub fn named<'a>(&self, m: &'a Msg) -> Cow<'a, Msg> {
        if m.mentions.is_empty() {
            return Cow::Borrowed(m);
        }
        let mut named = m.clone();
        named.text = self.readable(&m.text, &m.mentions);
        Cow::Owned(named)
    }

    /// Who wrote a message of a group.
    pub fn sender_name(&self, m: &Msg) -> String {
        m.sender_jid
            .as_ref()
            .and_then(|s| self.names.get(&self.canonical(s)).cloned())
            .or_else(|| m.sender.clone())
            .or_else(|| m.sender_jid.as_deref().map(|s| self.ids.label(s)))
            .unwrap_or_default()
    }

    /// Chats sorted by most recent activity.
    pub fn sorted_chats(&self) -> Vec<&Chat> {
        let mut v: Vec<&Chat> = self
            .chats
            .values()
            .filter(|c| self.ids.kind(&c.jid) != Kind::Hidden)
            .collect();
        v.sort_by_key(|c| std::cmp::Reverse(c.last_ts));
        v
    }
}

/// A placeholder for a hidden number, e.g. "+34∙∙∙∙∙∙∙70".
pub fn is_masked_number(name: &str) -> bool {
    name.contains(['∙', '•'])
}

fn canonical(aliases: &HashMap<String, String>, jid: &str) -> String {
    aliases.get(jid).map_or(jid, String::as_str).to_string()
}

/// Replace the previous reaction of the same person, unless this one is older.
fn add_reaction(m: &mut Msg, mut new: Reaction, aliases: &HashMap<String, String>) -> bool {
    new.sender_jid = new.sender_jid.map(|s| canonical(aliases, &s));
    let same_person =
        |old: &Reaction| old.sender_jid.as_deref().map(|s| canonical(aliases, s)) == new.sender_jid;
    if m.deleted
        || m.reactions
            .iter()
            .any(|old| same_person(old) && (old.ts > new.ts || *old == new))
    {
        return false;
    }
    m.reactions.retain(|old| !same_person(old));
    m.reactions.push(new);
    true
}

fn insert_sorted(messages: &mut Vec<Msg>, msg: Msg) {
    let pos = messages.partition_point(|m| m.ts <= msg.ts);
    messages.insert(pos, msg);
}

#[cfg(test)]
mod tests {
    use super::super::message::Media;
    use super::*;
    use crate::application::fakes::chats;

    const ANA: &str = "34600000001@s.whatsapp.net";
    const ANA_LID: &str = "111@lid";
    const GROUP: &str = "123@g.us";

    fn msg(id: &str, ts: i64) -> Msg {
        serde_json::from_value(serde_json::json!({
            "id": id, "from_me": false, "sender": null, "text": format!("text {id}"), "ts": ts
        }))
        .unwrap()
    }

    fn ids(st: &Chats, chat: &str) -> Vec<String> {
        st.chats[chat]
            .messages
            .iter()
            .map(|m| m.id.clone())
            .collect()
    }

    fn photo() -> Media {
        serde_json::from_str(r#"{"kind":"Image","mime":"image/jpeg"}"#).unwrap()
    }
    // ── Messages ──────────────────────────────────────────────────────────

    #[test]
    fn messages_are_sorted_by_time() {
        let mut st = chats();
        for (id, ts) in [("b", 20), ("c", 30), ("a", 10), ("b2", 20)] {
            assert!(st.push_message(ANA, msg(id, ts), false));
        }
        assert_eq!(ids(&st, ANA), ["a", "b", "b2", "c"]);
        assert_eq!(st.chats[ANA].last_ts, 30);
    }

    #[test]
    fn a_repeated_message_is_not_added_or_counted_again() {
        let mut st = chats();
        assert!(st.push_message(ANA, msg("a", 1), true));
        assert!(!st.push_message(ANA, msg("a", 1), true));
        assert_eq!(ids(&st, ANA), ["a"]);
        assert_eq!(st.chats[ANA].unread, 1);
    }

    fn mine(id: &str, ts: i64) -> Msg {
        Msg {
            from_me: true,
            ..msg(id, ts)
        }
    }

    #[test]
    fn our_messages_move_to_the_time_of_whatsapp() {
        let mut st = chats();
        st.push_message(ANA, mine("question", 460), false); // clock 6 minutes ahead
        st.push_message(ANA, msg("answer", 110), true);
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
        st.push_message(ANA, msg("answer", 110), false);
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
            Msg {
                text: "📷 Photo".into(),
                ..msg("a", 1)
            },
            false,
        );
        let copy = Msg {
            text: "caption".into(),
            media: Some(photo()),
            ..msg("a", 1)
        };
        st.push_message(ANA, copy, false);
        let m = st.find_msg_mut(ANA, "a").unwrap();
        assert_eq!(m.text, "caption");
        assert!(m.media.is_some());
    }

    #[test]
    fn only_received_messages_count_as_unread() {
        let mut st = chats();
        st.push_message(ANA, msg("a", 1), true);
        st.push_message(
            ANA,
            Msg {
                from_me: true,
                ..msg("b", 2)
            },
            true,
        );
        st.push_message(ANA, msg("old", 0), false);
        assert_eq!(st.chats[ANA].unread, 1);
    }

    #[test]
    fn the_oldest_messages_are_dropped_past_the_limit() {
        let mut st = chats();
        for i in 0..=MAX_MESSAGES_PER_CHAT {
            st.push_message(ANA, msg(&i.to_string(), i as i64), false);
        }
        let ids = ids(&st, ANA);
        assert_eq!(ids.len(), MAX_MESSAGES_PER_CHAT);
        assert_eq!(ids[0], "1");
    }

    #[test]
    fn edits_and_deletions_reach_the_message() {
        let mut st = chats();
        st.push_message(
            ANA,
            Msg {
                media: Some(photo()),
                ..msg("a", 1)
            },
            false,
        );
        st.apply_edit(ANA, "a", "new", &[]);
        let m = st.find_msg_mut(ANA, "a").unwrap();
        assert!(m.edited && m.text == "new");

        st.apply_revoke(ANA, "a");
        let m = st.find_msg_mut(ANA, "a").unwrap();
        assert!(m.deleted && m.text.is_empty() && m.media.is_none());

        st.remove_message(ANA, "a");
        assert!(ids(&st, ANA).is_empty());
    }

    // ── Reactions ─────────────────────────────────────────────────────────

    fn reaction(who: Option<&str>, emoji: &str, ts: i64) -> Reaction {
        Reaction {
            sender_jid: who.map(Into::into),
            emoji: emoji.into(),
            ts,
        }
    }

    fn emojis(st: &Chats) -> Vec<&str> {
        let reactions = &st.chats[ANA].messages[0].reactions;
        reactions.iter().map(|r| r.emoji.as_str()).collect()
    }

    #[test]
    fn each_person_has_one_reaction_and_the_newest_wins() {
        let mut st = chats();
        st.push_message(ANA, msg("a", 1), false);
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
        assert!(!st.react(ANA_LID, "a", reaction(Some(ANA_LID), "👍", 10)));
        st.add_alias(ANA_LID, ANA);
        // The same id in another chat is another message.
        st.push_message("123@g.us", msg("a", 1), false);
        st.push_message(ANA, msg("a", 1), false);
        assert_eq!(emojis(&st), ["👍"]);
        assert!(st.chats["123@g.us"].messages[0].reactions.is_empty());
        assert!(st.early_reactions.is_empty());
    }

    #[test]
    fn a_reaction_finds_its_message_when_the_two_forms_of_a_contact_meet() {
        let mut st = chats();
        st.push_message(ANA, msg("a", 1), false);
        st.react(ANA_LID, "a", reaction(Some(ANA_LID), "👍", 10));
        st.add_alias(ANA_LID, ANA);
        assert_eq!(emojis(&st), ["👍"]);
        assert!(st.early_reactions.is_empty());
    }

    #[test]
    fn the_two_forms_of_a_contact_react_once() {
        let mut st = chats();
        st.push_message(ANA, msg("a", 1), false);
        st.react(ANA, "a", reaction(Some(ANA_LID), "👍", 10));
        st.add_alias(ANA_LID, ANA);
        st.react(ANA_LID, "a", reaction(Some(ANA), "😂", 20));
        assert_eq!(emojis(&st), ["😂"]);
    }

    #[test]
    fn an_old_copy_adds_reactions_but_does_not_bring_back_removed_ones() {
        let mut st = chats();
        st.push_message(ANA, msg("a", 1), false);
        st.react(ANA, "a", reaction(Some(ANA), "👍", 10));
        st.react(ANA, "a", reaction(Some(ANA), "", 20));
        let copy = Msg {
            reactions: vec![reaction(Some(ANA), "👍", 10), reaction(None, "🙏", 5)],
            ..msg("a", 1)
        };
        st.push_message(ANA, copy, false);
        assert_eq!(emojis(&st), ["", "🙏"]);
    }

    #[test]
    fn a_readable_copy_keeps_the_reactions_and_a_deletion_removes_them() {
        let mut st = chats();
        let waiting = Msg {
            waiting: true,
            ..msg("a", 1)
        };
        st.push_message(ANA, waiting, false);
        st.react(ANA, "a", reaction(Some(ANA), "👍", 10));
        st.push_message(ANA, msg("a", 1), false);
        assert_eq!(emojis(&st), ["👍"]);
        st.apply_revoke(ANA, "a");
        assert!(!st.react(ANA, "a", reaction(None, "👍", 20)));
        assert!(emojis(&st).is_empty());
    }

    // ── People and names ──────────────────────────────────────────────────

    #[test]
    fn the_two_forms_of_a_contact_become_one_chat() {
        let mut st = chats();
        st.push_message(ANA_LID, msg("b", 2), true);
        st.push_message(ANA, msg("a", 1), true);
        st.set_name(ANA_LID, "Ana", false);
        st.add_alias(ANA_LID, ANA);

        assert!(!st.chats.contains_key(ANA_LID));
        assert_eq!(ids(&st, ANA), ["a", "b"]);
        assert_eq!((st.chats[ANA].unread, st.chats[ANA].last_ts), (2, 2));
        assert_eq!(st.display_name(ANA), "Ana");
        assert_eq!(st.alias_of(ANA).as_deref(), Some(ANA_LID));

        // Later messages under the old form go to the same chat.
        st.push_message(ANA_LID, msg("c", 3), false);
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
    fn chats_are_sorted_by_activity_without_broadcasts() {
        let mut st = chats();
        for (jid, ts) in [
            (ANA, 1),
            (GROUP, 9),
            ("status@broadcast", 10),
            ("7@newsletter", 11),
        ] {
            st.push_message(jid, msg("m", ts), false);
        }
        let jids: Vec<_> = st.sorted_chats().iter().map(|c| c.jid.as_str()).collect();
        assert_eq!(jids, [GROUP, ANA]);
    }

    /// A message of the other person, sent at `ts`.
    fn received(st: &mut Chats, id: &str, ts: i64) {
        let message = serde_json::json!({
            "id": id, "from_me": false, "sender": null, "sender_jid": null, "text": id, "ts": ts
        });
        st.push_message(ANA, serde_json::from_value(message).unwrap(), true);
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
}
