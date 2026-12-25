//! The rules of Xat: chats, messages and people. Nothing here knows about any messaging service,
//! the disk, the network or the apps.

mod chat;
mod chat_map;
mod chats;
mod color;
mod ids;
mod link;
mod mention;
mod message;
mod mute;
mod news;
mod people;
mod reaction;
mod recording;

pub use chat::{Chat, Completed};
pub use chats::{Author, Chats, EarlyReaction, UnsentRead};
pub use color::person_color;
pub use ids::{Ids, Kind};
pub use link::{absolute, first_link, host};
pub use mention::{Mention, encode, matches, typed_mention};
pub use message::{LinkPreview, Media, MediaKind, Message, Quote, is_media_placeholder};
pub use mute::Mute;
pub use news::{Change, NewsSection, ReleaseNotes, Version, unseen};
pub use people::{People, is_masked_number};
pub use reaction::{QUICK_REACTIONS, Reaction, emoji_sections, group_reactions, same_emoji};
pub use recording::Recording;
