//! What a channel receives. Its adapter turns the protocol into these events, and here they
//! reach the chats: this is the same for every channel.

use super::{AppState, notifications};
use crate::domain::{LinkPreview, Msg, Reaction};

#[derive(Debug)]
pub enum Incoming {
    /// A message, or the readable copy of one that was `Unreadable`. `late` if it was sent while
    /// Xat was not connected.
    Message { chat: String, msg: Msg, late: bool },
    /// A message that cannot be read, with a notice as its text. `copy_expected` if a readable
    /// copy may arrive.
    Unreadable {
        chat: String,
        msg: Msg,
        late: bool,
        copy_expected: bool,
    },
    /// This was not a message to show, so a notice that waits for it is of no use.
    NotShown { chat: String, id: String },
    Edited {
        chat: String,
        id: String,
        text: String,
        mentions: Vec<String>,
        link: Option<LinkPreview>,
    },
    /// Deleted for everyone.
    Deleted { chat: String, id: String },
    /// `reaction` has no sender when it is ours, from another device.
    Reacted {
        chat: String,
        id: String,
        reaction: Reaction,
    },
    /// Two identifiers of the same person. Their chat goes under `id`.
    SamePerson { alias: String, id: String },
    /// The name that someone gives themselves.
    OwnName { id: String, name: String },
    /// The name that the user gave to someone.
    ContactName { id: String, name: String },
    /// A message from before, which counts for nothing new.
    OldMessage { chat: String, msg: Msg },
    /// What the history says of a chat, after its messages.
    ChatSummary {
        chat: String,
        name: Option<String>,
        unread: Option<u32>,
        last_ts: i64,
    },
    /// Everyone in a group, as the group knows them.
    Group {
        id: String,
        name: Option<String>,
        members: Vec<String>,
    },
}

pub fn apply_all(st: &mut AppState, events: Vec<Incoming>) {
    for event in events {
        apply(st, event);
    }
}

pub fn apply(st: &mut AppState, event: Incoming) {
    match event {
        Incoming::Message { chat, msg, late } => {
            let id = msg.id.clone();
            let canonical = st.data.canonical(&chat);
            let was_waiting = st.data.find_msg(&canonical, &id).is_some_and(|m| m.waiting);
            if st.data.push_message(&chat, msg, true) || was_waiting {
                notifications::received(st, &chat, &id, late || was_waiting);
            }
        }
        Incoming::Unreadable {
            chat,
            mut msg,
            late,
            copy_expected,
        } => {
            msg.waiting = true;
            let id = msg.id.clone();
            // The copy is what deserves a notification.
            if st.data.push_message(&chat, msg, true) && !copy_expected {
                notifications::received(st, &chat, &id, late);
            }
        }
        Incoming::NotShown { chat, id } => st.data.drop_waiting(&chat, &id),
        Incoming::Edited {
            chat,
            id,
            text,
            mentions,
            link,
        } => {
            st.data.apply_edit(&chat, &id, &text, &mentions);
            let chat = st.data.canonical(&chat);
            if let Some(m) = st.data.find_msg_mut(&chat, &id) {
                m.link = link;
            }
        }
        Incoming::Deleted { chat, id } => st.data.apply_revoke(&chat, &id),
        Incoming::Reacted { chat, id, reaction } => {
            let ours = reaction.sender_jid.is_none();
            if st.data.react(&chat, &id, reaction) && ours {
                // Chosen on another device: there is nothing left to undo here.
                st.changing_reactions.remove(&id);
            }
        }
        Incoming::SamePerson { alias, id } => st.data.add_alias(&alias, &id),
        Incoming::OwnName { id, name } => st.data.set_name(&id, &name, false),
        Incoming::ContactName { id, name } => st.data.set_name(&id, &name, true),
        Incoming::OldMessage { chat, msg } => {
            st.data.push_message(&chat, msg, false);
        }
        Incoming::ChatSummary {
            chat,
            name,
            unread,
            last_ts,
        } => {
            let chat = st.data.canonical(&chat);
            let chat = st.data.chat_mut(&chat);
            chat.last_ts = chat.last_ts.max(last_ts);
            chat.unread = unread.unwrap_or(chat.unread);
            chat.name = name.or(chat.name.take());
        }
        Incoming::Group { id, name, members } => {
            if name.is_some() {
                st.data.chat_mut(&id).name = name;
            }
            st.members.insert(id, members);
        }
    }
}
