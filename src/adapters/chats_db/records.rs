//! What is saved of each thing, as JSON. The names are the ones of the first versions, and people
//! still have files with them: a field can be added, but not renamed or removed. The ones with a
//! default are missing in the files of some older version.

mod conversions;

use crate::domain::MediaKind;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::ops::Not;

/// The account: everything but its chats.
#[derive(Serialize, Deserialize)]
pub struct AccountRecord {
    names: HashMap<String, String>,
    lid_to_pn: HashMap<String, String>,
    #[serde(default)]
    me: Vec<String>,
    #[serde(default)]
    mutes: HashMap<String, MuteRecord>,
    #[serde(default)]
    mutes_synced: bool,
    #[serde(default)]
    read_elsewhere: VecDeque<String>,
    #[serde(default)]
    unsent_reads: Vec<UnsentReadRecord>,
    #[serde(default)]
    early_reactions: VecDeque<EarlyReactionRecord>,
}

/// The whole file of 0.6.0 and older, with the chats and their messages inside.
#[derive(Deserialize)]
pub struct OldFile {
    #[serde(default)]
    chats: HashMap<String, OldChat>,
    #[serde(flatten)]
    account: AccountRecord,
}

#[derive(Deserialize)]
struct OldChat {
    #[serde(default)]
    messages: Vec<MessageRecord>,
    #[serde(flatten)]
    chat: ChatRecord,
}

/// A chat without its messages, which are saved one by one.
#[derive(Serialize, Deserialize)]
pub struct ChatRecord {
    jid: String,
    name: Option<String>,
    unread: u32,
    last_ts: i64,
    #[serde(default)]
    quotes_synced: bool,
    #[serde(default)]
    links_synced: bool,
    #[serde(default)]
    times_synced: bool,
    #[serde(default)]
    reactions_synced: bool,
    #[serde(default)]
    mentions_synced: bool,
    #[serde(default)]
    read_until: i64,
}

#[derive(Serialize, Deserialize)]
pub struct MessageRecord {
    id: String,
    from_me: bool,
    #[serde(default)]
    sender_jid: Option<String>,
    sender: Option<String>,
    text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    mentions: Vec<String>,
    ts: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    media: Option<MediaRecord>,
    #[serde(default, skip_serializing_if = "Not::not")]
    edited: bool,
    #[serde(default, skip_serializing_if = "Not::not")]
    deleted: bool,
    #[serde(default, skip_serializing_if = "Not::not")]
    waiting: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    quote: Option<QuoteRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    link: Option<LinkRecord>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    reactions: Vec<ReactionRecord>,
}

#[derive(Serialize, Deserialize)]
struct MediaRecord {
    kind: KindRecord,
    mime: String,
    #[serde(default)]
    file_name: Option<String>,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    width: u32,
    #[serde(default)]
    height: u32,
    #[serde(default)]
    seconds: u32,
    #[serde(default)]
    proto: String,
    #[serde(default)]
    thumb: Option<String>,
    #[serde(default)]
    local: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    transcript: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct QuoteRecord {
    id: String,
    #[serde(default)]
    sender_jid: Option<String>,
    #[serde(default)]
    text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    mentions: Vec<String>,
    #[serde(default)]
    kind: Option<KindRecord>,
    #[serde(default)]
    seconds: u32,
    #[serde(default)]
    file_name: Option<String>,
    #[serde(default)]
    thumb: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct LinkRecord {
    url: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    thumb: Option<String>,
    #[serde(default, skip_serializing_if = "Not::not")]
    wide: bool,
}

#[derive(Serialize, Deserialize)]
struct ReactionRecord {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sender_jid: Option<String>,
    emoji: String,
    #[serde(default)]
    ts: i64,
}

#[derive(Serialize, Deserialize)]
struct EarlyReactionRecord {
    chat: String,
    id: String,
    reaction: ReactionRecord,
}

#[derive(Serialize, Deserialize)]
struct UnsentReadRecord {
    chat: String,
    id: String,
    sender: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct MuteRecord {
    until: i64,
    changed: i64,
}

#[derive(Serialize, Deserialize)]
struct KindRecord(#[serde(with = "KindNames")] MediaKind);

#[derive(Serialize, Deserialize)]
#[serde(remote = "MediaKind")]
enum KindNames {
    Image,
    Video,
    Gif,
    Audio,
    Voice,
    Document,
    Sticker,
}
