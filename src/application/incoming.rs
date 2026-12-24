//! What a channel receives. Its adapter turns the protocol into these events, and here they
//! reach the chats: this is the same for every channel.

use super::commands::Context;
use super::{AppState, Status, notifications, reads};
use crate::domain::{LinkPreview, Msg, Mute, Reaction};
use crate::texts::{TextKey, localized};
use std::time::Duration;

#[derive(Debug)]
pub enum Incoming {
    /// A connection is on its way.
    Starting,
    /// A code to link the account, and how long it lasts.
    Qr {
        code: String,
        lasts: Duration,
    },
    /// Nobody scanned a code in time.
    QrExpired,
    /// The account was just linked, and its chats are on their way.
    Linked,
    /// `me` are the identifiers of the user. Replies name them by the first one.
    Connected {
        me: Vec<String>,
    },
    /// The connection ended. Without a reason, it is being tried again.
    Disconnected {
        reason: Option<String>,
    },
    /// The account is no longer linked.
    LoggedOut,
    /// Everything that was waiting has arrived.
    UpToDate,
    /// The time of the service, in Unix seconds.
    Clock {
        now: i64,
    },
    /// The service got our message at this time.
    Delivered {
        id: String,
        ts: i64,
    },
    /// A message, or the readable copy of one that was `Unreadable`. `late` if it was sent while
    /// Xat was not connected.
    Message {
        chat: String,
        msg: Msg,
        late: bool,
    },
    /// A message that cannot be read, with a notice as its text. `copy_expected` if a readable
    /// copy may arrive.
    Unreadable {
        chat: String,
        msg: Msg,
        late: bool,
        copy_expected: bool,
    },
    /// This was not a message to show, so a notice that waits for it is of no use.
    NotShown {
        chat: String,
        id: String,
    },
    Edited {
        chat: String,
        id: String,
        text: String,
        mentions: Vec<String>,
        link: Option<LinkPreview>,
    },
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
        msg: Msg,
    },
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

impl Context {
    pub fn receive(&self, events: Vec<Incoming>) {
        for event in &events {
            // Fetched again the next time it is shown.
            if let Incoming::PictureChanged { id } = event {
                self.files.forget_picture(id);
            }
        }
        apply_all(&mut self.state.lock().unwrap(), events);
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
        Incoming::Starting => st.status = Status::Starting,
        Incoming::Qr { code, lasts } => {
            st.show_qr(code, lasts, chrono::Utc::now().timestamp());
        }
        Incoming::QrExpired => st.status = Status::QrExpired,
        Incoming::Linked => st.status = Status::Syncing,
        Incoming::Connected { me } => {
            if !me.is_empty() && st.data.me != me {
                st.data.me = me;
                st.data.dirty = true;
            }
            if st.status != Status::Syncing || !st.data.chats.is_empty() {
                st.status = Status::Connected;
            }
        }
        Incoming::Disconnected { reason } => {
            let reason = reason.unwrap_or_else(|| localized(TextKey::Reconnecting));
            st.status = Status::Disconnected(reason);
            st.forget_contact_online();
        }
        Incoming::LoggedOut => {
            st.clear();
            st.status = Status::LoggedOut;
        }
        Incoming::UpToDate => {
            if st.status == Status::Syncing {
                st.status = Status::Connected;
            }
        }
        Incoming::Clock { now } => st.set_clock(now),
        Incoming::Delivered { id, ts } => st.confirm_time(&id, ts),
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
        Incoming::DeletedForMe { chat, id } => {
            let chat = st.data.canonical(&chat);
            st.data.remove_message(&chat, &id);
        }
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
        Incoming::PictureChanged { id } => {
            st.avatars.remove(&id);
        }
        Incoming::Online { id, online } => st.set_contact_online(&id, online),
        Incoming::Read { ids, who } => {
            // The other receipts say what others did with our messages.
            if who.is_none_or(|who| st.data.is_me(&who)) {
                reads::on_another_device(st, &ids);
            }
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::fakes::state;

    const ANA: &str = "34600000001@s.whatsapp.net";
    const ME: &str = "34600000009@s.whatsapp.net";

    fn received(id: &str) -> Incoming {
        let msg = serde_json::json!({
            "id": id, "from_me": false, "sender": null, "text": "hello", "ts": 1
        });
        Incoming::Message {
            chat: ANA.into(),
            msg: serde_json::from_value(msg).unwrap(),
            late: false,
        }
    }

    #[test]
    fn a_new_account_is_connected_when_its_chats_arrive() {
        let mut st = state();
        let me = vec![ME.to_string()];
        apply_all(&mut st, vec![Incoming::Linked, Incoming::Connected { me }]);
        assert_eq!(st.status, Status::Syncing);
        apply_all(&mut st, vec![received("a"), Incoming::UpToDate]);
        assert_eq!(st.status, Status::Connected);
        assert_eq!(st.data.me, [ME]);
    }

    #[test]
    fn only_what_the_user_read_is_read_here() {
        for (who, unread) in [(Some(ANA), 1), (Some(ME), 0), (None, 0)] {
            let mut st = state();
            st.data.me = vec![ME.into()];
            apply(&mut st, received("a"));
            let read = Incoming::Read {
                ids: vec!["a".into()],
                who: who.map(Into::into),
            };
            apply(&mut st, read);
            assert_eq!(st.data.chats[ANA].unread, unread);
        }
    }

    #[test]
    fn logging_out_leaves_nothing() {
        let mut st = state();
        apply_all(&mut st, vec![received("a"), Incoming::LoggedOut]);
        assert!(st.data.chats.is_empty());
        assert_eq!(st.status, Status::LoggedOut);
    }
}
