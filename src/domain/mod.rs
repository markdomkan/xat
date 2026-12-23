//! The rules of Xat: chats, messages and people. Nothing here knows about WhatsApp's
//! protocol, the disk, the network or the apps.

mod chats;
mod color;
mod jid;
mod link;
mod mention;
mod message;
mod mute;
mod reaction;

pub use chats::{Chats, UnsentRead};
pub use color::person_color;
pub use jid::{is_broadcast, is_group, is_masked_number, is_person, pretty_jid, strip_device};
pub use link::{absolute, first_link};
pub use mention::{Mention, encode, matches, typed_mention};
pub use message::{LinkPreview, Media, MediaKind, Msg, Quote, is_media_placeholder, media_label};
pub use mute::Mute;
pub use reaction::{QUICK_REACTIONS, Reaction, emoji_sections, group_reactions, same_emoji};
