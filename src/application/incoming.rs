//! What a channel receives. Its adapter turns the protocol into these events, and here they
//! reach the chats: this is the same for every channel.

use super::commands::Context;
use super::connection::{self, ConnectionEvent};
use super::{AppState, notifications, reads};
use crate::domain::{LinkPreview, Message, Mute, Reaction};

#[derive(Debug)]
pub enum Incoming {
    Connection(ConnectionEvent),
    /// The time of the service, in Unix seconds.
    Clock {
        now: i64,
    },
    /// The service got our message at this time.
    Delivered {
        id: String,
        ts: i64,
    },
    /// A message, or the readable copy of one that was `Unreadable`.
    Message(Arrival),
    /// A message that cannot be read, with a notice as its text. `copy_expected` if a readable
    /// copy may arrive.
    Unreadable {
        arrival: Arrival,
        copy_expected: bool,
    },
    /// This was not a message to show, so a notice that waits for it is of no use.
    NotShown {
        chat: String,
        id: String,
    },
    Edited(Edit),
    /// Deleted for everyone.
    Deleted {
        chat: String,
        id: String,
    },
    /// The user deleted it only for them, on another device.
    DeletedForMe {
        chat: String,
        id: String,
    },
    /// `reaction` has no sender when it is ours, from another device.
    Reacted {
        chat: String,
        id: String,
        reaction: Reaction,
    },
    /// Two identifiers of the same person. Their chat goes under `id`.
    SamePerson {
        alias: String,
        id: String,
    },
    /// The name that someone gives themselves.
    OwnName {
        id: String,
        name: String,
    },
    /// The name that the user gave to someone.
    ContactName {
        id: String,
        name: String,
    },
    /// A message from before, which counts for nothing new.
    OldMessage {
        chat: String,
        message: Message,
    },
    ChatSummary(ChatSummary),
    Group(Group),
    PictureChanged {
        id: String,
    },
    /// Someone came online or left.
    Online {
        id: String,
        online: bool,
    },
    /// These messages were read. `who` is missing when it was the user, on another device.
    Read {
        ids: Vec<String>,
        who: Option<String>,
    },
    /// The user marked a chat as read on another device, up to this time.
    MarkedRead {
        chat: String,
        until: i64,
    },
    Muted {
        chat: String,
        mute: Mute,
    },
    /// All the muted chats have arrived.
    AllMutes,
}

/// A message that arrives.
#[derive(Debug)]
pub struct Arrival {
    pub chat: String,
    pub message: Message,
    /// It was sent while Xat was not connected.
    pub late: bool,
}

/// The new text of a message.
#[derive(Debug)]
pub struct Edit {
    pub chat: String,
    pub id: String,
    pub text: String,
    pub mentions: Vec<String>,
    pub link: Option<LinkPreview>,
}

/// What the history says of a chat, after its messages.
#[derive(Debug)]
pub struct ChatSummary {
    pub chat: String,
    pub name: Option<String>,
    pub unread: Option<u32>,
    pub last_ts: i64,
}

/// Everyone in a group, as the group knows them.
#[derive(Debug)]
pub struct Group {
    pub id: String,
    pub name: Option<String>,
    pub members: Vec<String>,
}

impl From<ConnectionEvent> for Incoming {
    fn from(event: ConnectionEvent) -> Self {
        Self::Connection(event)
    }
}

impl Context {
    pub fn receive(&self, events: Vec<Incoming>) {
        for event in &events {
            // Fetched again the next time it is shown.
            if let Incoming::PictureChanged { id } = event {
                self.tools.files.forget_picture(id);
            }
        }
        apply_all(&mut self.state(), events);
        (self.repaint)();
    }
}

pub fn apply_all(st: &mut AppState, events: Vec<Incoming>) {
    for event in events {
        apply(st, event);
    }
}

pub fn apply(st: &mut AppState, event: Incoming) {
    match event {
        Incoming::Connection(event) => connection::apply(st, event),
        Incoming::Clock { now } => st.clock.set(now),
        Incoming::Delivered { id, ts } => st.confirm_time(&id, ts),
        Incoming::Message(arrival) => message(st, arrival),
        Incoming::Unreadable {
            arrival,
            copy_expected,
        } => unreadable(st, arrival, copy_expected),
        Incoming::NotShown { chat, id } => st.data.drop_waiting(&chat, &id),
        Incoming::Edited(edit) => edited(st, edit),
        Incoming::Deleted { chat, id } => st.data.apply_deletion(&chat, &id),
        Incoming::DeletedForMe { chat, id } => {
            let chat = st.data.people.canonical(&chat);
            st.data.remove_message(&chat, &id);
        }
        Incoming::Reacted { chat, id, reaction } => reacted(st, &chat, &id, reaction),
        Incoming::SamePerson { alias, id } => st.data.add_alias(&alias, &id),
        Incoming::OwnName { id, name } => st.data.set_name(&id, &name, false),
        Incoming::ContactName { id, name } => st.data.set_name(&id, &name, true),
        Incoming::OldMessage { chat, message } => {
            st.data.push_message(&chat, message, false);
        }
        Incoming::ChatSummary(summary) => summarized(st, summary),
        Incoming::Group(group) => group_known(st, group),
        Incoming::PictureChanged { id } => {
            st.avatars.remove(&id);
        }
        Incoming::Online { id, online } => st.set_contact_online(&id, online),
        Incoming::Read { ids, who } => read(st, &ids, who.as_deref()),
        Incoming::MarkedRead { chat, until } => {
            reads::marked_on_another_device(st, &chat, until);
        }
        Incoming::Muted { chat, mute } => st.data.set_mute(&chat, mute),
        Incoming::AllMutes => {
            st.data.mutes_synced = true;
            st.data.dirty = true;
        }
    }
}

fn message(st: &mut AppState, arrival: Arrival) {
    let Arrival {
        chat,
        message,
        late,
    } = arrival;
    let id = message.id.clone();
    let known = st.data.message(&st.data.people.canonical(&chat), &id);
    let was_waiting = known.is_some_and(|m| m.waiting);
    if st.data.push_message(&chat, message, true) || was_waiting {
        notifications::received(st, &chat, &id, late || was_waiting);
    }
}

fn unreadable(st: &mut AppState, arrival: Arrival, copy_expected: bool) {
    let Arrival {
        chat,
        mut message,
        late,
    } = arrival;
    message.waiting = true;
    let id = message.id.clone();
    // The copy is what deserves a notification.
    if st.data.push_message(&chat, message, true) && !copy_expected {
        notifications::received(st, &chat, &id, late);
    }
}

fn edited(st: &mut AppState, edit: Edit) {
    let chat = st.data.people.canonical(&edit.chat);
    st.data
        .apply_edit(&chat, &edit.id, &edit.text, &edit.mentions);
    if let Some(m) = st.data.message_mut(&chat, &edit.id) {
        m.link = edit.link;
    }
}

fn reacted(st: &mut AppState, chat: &str, id: &str, reaction: Reaction) {
    let ours = reaction.sender_id.is_none();
    if st.data.react(chat, id, reaction) && ours {
        // Chosen on another device: there is nothing left to undo here.
        st.changing_reactions.remove(id);
    }
}

fn summarized(st: &mut AppState, summary: ChatSummary) {
    let id = st.data.people.canonical(&summary.chat);
    let chat = st.data.chat_mut(&id);
    chat.last_ts = chat.last_ts.max(summary.last_ts);
    chat.unread = summary.unread.unwrap_or(chat.unread);
    chat.name = summary.name.or(chat.name.take());
}

fn group_known(st: &mut AppState, group: Group) {
    if group.name.is_some() {
        st.data.chat_mut(&group.id).name = group.name;
    }
    st.members.insert(group.id, group.members);
}

fn read(st: &mut AppState, ids: &[String], who: Option<&str>) {
    // The other receipts say what others did with our messages.
    if who.is_none_or(|who| st.data.people.is_me(who)) {
        reads::on_another_device(st, ids);
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/incoming.rs"]
mod tests;
