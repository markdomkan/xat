//! People and messages of an invented channel.

use crate::application::AppState;
use crate::domain::{Chats, Ids, Kind, Media, MediaKind, Message, Quote, Reaction};

pub const ANA: &str = "ana";
/// Another identifier of Ana, which does not say her number.
pub const ANA_ALIAS: &str = "ana-alias";
pub const BERTA: &str = "berta";
pub const ME: &str = "me";
pub const MY_ALIAS: &str = "me-alias";
pub const GROUP: &str = "group-friends";
/// Not a chat to show.
pub const HIDDEN: &str = "hidden-statuses";

pub struct TestIds;

impl Ids for TestIds {
    fn kind(&self, id: &str) -> Kind {
        match id.split_once('-') {
            Some(("group", _)) => Kind::Group,
            Some(("hidden", _)) => Kind::Hidden,
            _ => Kind::Person,
        }
    }

    fn number(&self, id: &str) -> Option<String> {
        let number = match id {
            ANA => "+34600000001",
            BERTA => "+34600000002",
            ME => "+34600000009",
            _ => return None,
        };
        Some(number.into())
    }
}

/// Empty chats of a channel that has groups and phone numbers.
pub fn chats() -> Chats {
    Chats {
        ids: &TestIds,
        ..Default::default()
    }
}

pub fn state() -> AppState {
    AppState {
        data: chats(),
        ..Default::default()
    }
}

/// A received message.
pub fn message(id: &str, ts: i64) -> Message {
    Message {
        id: id.into(),
        text: format!("text {id}"),
        ts,
        ..Default::default()
    }
}

/// One of ours.
pub fn mine(id: &str, ts: i64) -> Message {
    Message {
        from_me: true,
        ..message(id, ts)
    }
}

/// A message with only media, that `FakeChannel` can download.
pub fn with_media(id: &str, kind: MediaKind) -> Message {
    Message {
        text: String::new(),
        media: Some(media(kind)),
        ..message(id, 1)
    }
}

pub fn media(kind: MediaKind) -> Media {
    Media {
        source: "good".into(),
        ..Media::new(kind, "type/subtype")
    }
}

/// The reaction of someone, or ours.
pub fn reaction(who: Option<&str>, emoji: &str, ts: i64) -> Reaction {
    Reaction {
        sender_id: who.map(Into::into),
        emoji: emoji.into(),
        ts,
    }
}

pub fn quote(sender: &str, text: &str) -> Quote {
    Quote {
        id: "quoted".into(),
        sender_id: Some(sender.into()),
        text: text.into(),
        ..Default::default()
    }
}
