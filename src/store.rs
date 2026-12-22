//! In-memory chat model shared between the WhatsApp backend and the UI,
//! persisted to a small JSON file so chats survive restarts (WhatsApp only
//! sends full history once, right after pairing).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// Maximum messages kept per chat (keeps memory and the JSON file small).
const MAX_MESSAGES_PER_CHAT: usize = 500;

#[derive(Debug, Clone, Default, PartialEq)]
pub enum Status {
    #[default]
    Starting,
    /// Waiting for the user to scan this QR payload with their phone.
    Qr(String),
    Syncing,
    Connected,
    Disconnected(String),
    LoggedOut,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Msg {
    pub id: String,
    pub from_me: bool,
    /// Sender jid (groups only; needed for read receipts and names).
    #[serde(default)]
    pub sender_jid: Option<String>,
    /// Sender push name as a fallback display name (groups only).
    pub sender: Option<String>,
    pub text: String,
    /// Unix seconds.
    pub ts: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media: Option<Media>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub edited: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub deleted: bool,
    /// The message this one replies to, as quoted inside it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quote: Option<Quote>,
    /// Preview card of the first link in the text, as the sender's app built it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<LinkPreview>,
}

/// Link preview carried inside a text message (`ExtendedTextMessage`): WhatsApp
/// fetches the page on the sender's device, so receivers never contact the site.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LinkPreview {
    /// The link as it appears in the text (`matched_text`).
    pub url: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: String,
    /// Thumbnail on disk, if the message carried one.
    #[serde(default)]
    pub thumb: Option<String>,
    /// The thumbnail is landscape (shown as a banner above the title).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub wide: bool,
}

/// Snapshot of a quoted message carried inside a reply (`ContextInfo`), so the
/// quote shows even when the original is not in the local history.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Quote {
    /// Id of the quoted message (`stanza_id`).
    pub id: String,
    /// Author of the quoted message (`participant`), without device suffix.
    #[serde(default)]
    pub sender_jid: Option<String>,
    /// Text or caption of the quoted message.
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub kind: Option<MediaKind>,
    #[serde(default)]
    pub seconds: u32,
    #[serde(default)]
    pub file_name: Option<String>,
    /// Thumbnail of quoted media on disk.
    #[serde(default)]
    pub thumb: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaKind {
    Image,
    Video,
    Gif,
    Audio,
    Voice,
    Document,
    Sticker,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Media {
    pub kind: MediaKind,
    pub mime: String,
    #[serde(default)]
    pub file_name: Option<String>,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
    #[serde(default)]
    pub seconds: u32,
    /// Base64 of the encoded `wa::Message` (thumbnail stripped), needed to
    /// download the media later.
    #[serde(default)]
    pub proto: String,
    /// Path of the thumbnail on disk, if the message carried one.
    #[serde(default)]
    pub thumb: Option<String>,
    /// Path of the downloaded (or sent) file on disk.
    #[serde(default)]
    pub local: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Avatar {
    Loading,
    None,
    Path(String),
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Chat {
    pub jid: String,
    pub name: Option<String>,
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
}

#[derive(Default, Serialize, Deserialize)]
pub struct Persisted {
    pub chats: HashMap<String, Chat>,
    /// jid -> best known name (address book name or push name).
    pub names: HashMap<String, String>,
    /// LID jid -> phone-number jid, used to merge the two forms of a DM.
    pub lid_to_pn: HashMap<String, String>,
    /// Our own jids (phone number and LID forms), to tell our quoted messages apart.
    #[serde(default)]
    pub me: Vec<String>,
}

#[derive(Default)]
pub struct AppState {
    pub status: Status,
    pub data: Persisted,
    pub dirty: bool,
    /// Chat jid -> profile picture state (runtime only; files are cached on disk).
    pub avatars: HashMap<String, Avatar>,
    /// Message ids whose media is currently downloading.
    pub downloading: std::collections::HashSet<String>,
    /// The ones among them that expired and wait for the phone to upload them again.
    pub asking_phone: std::collections::HashSet<String>,
    /// Message ids whose download failed (so we don't retry in a loop).
    pub failed: std::collections::HashSet<String>,
    /// Transient error/info shown in the UI.
    pub toast: Option<String>,
    /// Link previews built for the composer, by link as written (runtime only).
    pub previews: HashMap<String, crate::preview::Preview>,
}

pub fn media_dir() -> PathBuf {
    let dir = data_dir().join("media");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn avatar_dir() -> PathBuf {
    let dir = data_dir().join("avatars");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Make an id or jid safe to use as a file name.
pub fn safe_name(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

pub fn data_dir() -> PathBuf {
    let dir = dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("xat");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn chats_file() -> PathBuf {
    data_dir().join("chats.json")
}

impl AppState {
    pub fn load() -> Self {
        let data = std::fs::read(chats_file())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Self {
            data,
            ..Default::default()
        }
    }

    pub fn save(&mut self) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        match serde_json::to_vec(&self.data) {
            Ok(bytes) => {
                let tmp = chats_file().with_extension("json.tmp");
                if std::fs::write(&tmp, bytes).is_ok() {
                    let _ = std::fs::rename(tmp, chats_file());
                }
            }
            Err(e) => log::error!("failed to serialize chats: {e}"),
        }
    }

    /// Wipe everything (used after logout).
    pub fn clear(&mut self) {
        self.data = Persisted::default();
        self.dirty = true;
    }

    /// Map a LID jid to its phone-number form when known, so the same person
    /// does not show up as two separate chats.
    pub fn canonical(&self, jid: &str) -> String {
        let bare = strip_device(jid);
        self.data.lid_to_pn.get(&bare).cloned().unwrap_or(bare)
    }

    /// The LID form of a jid stored under its phone number, when known.
    pub fn lid_of(&self, jid: &str) -> Option<String> {
        self.data
            .lid_to_pn
            .iter()
            .find(|(_, pn)| pn.as_str() == jid)
            .map(|(lid, _)| lid.clone())
    }

    pub fn add_lid_mapping(&mut self, lid: &str, pn: &str) {
        let (lid, pn) = (strip_device(lid), strip_device(pn));
        if lid == pn || !lid.ends_with("@lid") {
            return;
        }
        self.data.lid_to_pn.insert(lid.clone(), pn.clone());
        // Merge a chat that was stored under the LID into the PN chat.
        if let Some(old) = self.data.chats.remove(&lid) {
            let chat = self.chat_mut(&pn);
            for m in old.messages {
                insert_sorted(&mut chat.messages, m);
            }
            chat.unread += old.unread;
            chat.last_ts = chat.last_ts.max(old.last_ts);
            if chat.name.is_none() {
                chat.name = old.name;
            }
        }
        if let Some(name) = self.data.names.get(&lid).cloned() {
            self.data.names.entry(pn).or_insert(name);
        }
        self.dirty = true;
    }

    pub fn set_name(&mut self, jid: &str, name: &str, overwrite: bool) {
        if name.trim().is_empty() {
            return;
        }
        let jid = self.canonical(jid);
        if overwrite || !self.data.names.contains_key(&jid) {
            self.data.names.insert(jid, name.to_string());
            self.dirty = true;
        }
    }

    pub fn chat_mut(&mut self, jid: &str) -> &mut Chat {
        self.dirty = true;
        self.data
            .chats
            .entry(jid.to_string())
            .or_insert_with(|| Chat {
                jid: jid.to_string(),
                ..Default::default()
            })
    }

    /// Adds a message (deduplicated by id). Returns true if it was new.
    pub fn push_message(&mut self, chat_jid: &str, msg: Msg, count_unread: bool) -> bool {
        let chat_jid = self.canonical(chat_jid);
        let chat = self.chat_mut(&chat_jid);
        if let Some(existing) = chat.messages.iter_mut().rev().find(|m| m.id == msg.id) {
            // Keep a downloaded file if we already had one.
            let mut changed = false;
            if existing.quote.is_none() && msg.quote.is_some() {
                existing.quote = msg.quote.clone();
                changed = true;
            }
            if existing.link.is_none() && msg.link.is_some() {
                existing.link = msg.link.clone();
                changed = true;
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
            if changed {
                self.dirty = true;
            }
            return false;
        }
        chat.last_ts = chat.last_ts.max(msg.ts);
        if count_unread && !msg.from_me {
            chat.unread += 1;
        }
        insert_sorted(&mut chat.messages, msg);
        if chat.messages.len() > MAX_MESSAGES_PER_CHAT {
            let excess = chat.messages.len() - MAX_MESSAGES_PER_CHAT;
            chat.messages.drain(..excess);
        }
        true
    }

    /// Apply an edit received from the network (or made locally).
    pub fn apply_edit(&mut self, chat: &str, id: &str, text: &str) {
        let chat = self.canonical(chat);
        if let Some(m) = self.find_msg_mut(&chat, id) {
            m.text = text.to_string();
            m.edited = true;
            self.dirty = true;
        }
    }

    /// Mark a message as deleted for everyone.
    pub fn apply_revoke(&mut self, chat: &str, id: &str) {
        let chat = self.canonical(chat);
        if let Some(m) = self.find_msg_mut(&chat, id) {
            m.deleted = true;
            m.text.clear();
            m.media = None;
            self.dirty = true;
        }
    }

    /// Remove a message from the local history ("delete for me").
    pub fn remove_message(&mut self, chat: &str, id: &str) {
        if let Some(c) = self.data.chats.get_mut(chat) {
            c.messages.retain(|m| m.id != id);
            self.dirty = true;
        }
    }

    pub fn find_msg_mut(&mut self, chat: &str, id: &str) -> Option<&mut Msg> {
        self.data
            .chats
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
            .data
            .chats
            .get(jid)
            .and_then(|c| c.name.as_ref())
            .filter(|n| !n.is_empty() && !is_masked_number(n));
        let contact_name = self.data.names.get(jid).filter(|n| !is_masked_number(n));
        let best = if is_group(jid) {
            chat_name.or(contact_name)
        } else {
            contact_name.or(chat_name)
        };
        best.cloned().unwrap_or_else(|| pretty_jid(jid))
    }

    /// Chats sorted by most recent activity.
    pub fn sorted_chats(&self) -> Vec<&Chat> {
        let mut v: Vec<&Chat> = self
            .data
            .chats
            .values()
            .filter(|c| !c.jid.ends_with("@broadcast") && !c.jid.ends_with("@newsletter"))
            .collect();
        v.sort_by_key(|c| std::cmp::Reverse(c.last_ts));
        v
    }
}

fn insert_sorted(messages: &mut Vec<Msg>, msg: Msg) {
    let pos = messages.partition_point(|m| m.ts <= msg.ts);
    messages.insert(pos, msg);
}

/// "34600111222:12@s.whatsapp.net" -> "34600111222@s.whatsapp.net"
/// Text that early versions stored instead of the media itself.
pub fn is_media_placeholder(text: &str) -> bool {
    ["🎤", "🎵", "📷", "🎥", "📄", "🎞"]
        .iter()
        .any(|p| text.starts_with(p))
}

pub fn strip_device(jid: &str) -> String {
    match jid.split_once('@') {
        Some((user, server)) => {
            let user = user.split(':').next().unwrap_or(user);
            format!("{user}@{server}")
        }
        None => jid.to_string(),
    }
}

pub fn pretty_jid(jid: &str) -> String {
    let user = jid.split('@').next().unwrap_or(jid);
    if jid.ends_with("@s.whatsapp.net") {
        format!("+{user}")
    } else {
        user.to_string()
    }
}

pub fn is_group(jid: &str) -> bool {
    jid.ends_with("@g.us")
}

/// WhatsApp's privacy placeholder for a hidden number, e.g. "+34∙∙∙∙∙∙∙70".
pub fn is_masked_number(name: &str) -> bool {
    name.contains(['∙', '•'])
}
