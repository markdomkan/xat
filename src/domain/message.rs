//! A message and the rules that only depend on it.

use super::reaction::Reaction;
use crate::texts::{TextKey, localized, localized_with, shown};
use serde::{Deserialize, Serialize};

/// How long after sending a message its text can be edited, in seconds.
const EDIT_WINDOW: i64 = 15 * 60;
/// How long it can be deleted for everyone, in seconds.
const REVOKE_WINDOW: i64 = 60 * 60 * 60;
/// Ids of messages that are not sent yet start with this.
const LOCAL_ID: &str = "local-";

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
    /// Jids of the people tagged in `text` with `@` (see `mention`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mentions: Vec<String>,
    /// Unix seconds.
    pub ts: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media: Option<Media>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub edited: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub deleted: bool,
    /// It could not be decrypted: `text` only says so until a readable copy arrives.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub waiting: bool,
    /// The message this one replies to, as quoted inside it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quote: Option<Quote>,
    /// Preview card of the first link in the text, as the sender's app built it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<LinkPreview>,
    /// Includes the removed ones (see `Reaction::emoji`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reactions: Vec<Reaction>,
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mentions: Vec<String>,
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
    /// What is said in it, if the user asked for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transcript: Option<String>,
}

impl Msg {
    /// WhatsApp has accepted it (or sent it to us), so it has its final id.
    pub fn has_server_id(&self) -> bool {
        !self.id.starts_with(LOCAL_ID)
    }

    pub fn can_reply(&self) -> bool {
        self.has_server_id() && !self.deleted
    }

    pub fn can_react(&self) -> bool {
        self.has_server_id() && !self.deleted && !self.waiting
    }

    /// Our own reaction, also if it was removed.
    pub fn my_reaction(&self) -> Option<&Reaction> {
        self.reactions.iter().find(|r| r.sender_jid.is_none())
    }

    /// Put our own reaction, or none, whatever there was before.
    pub fn set_my_reaction(&mut self, reaction: Option<Reaction>) {
        self.reactions.retain(|r| r.sender_jid.is_some());
        self.reactions.extend(reaction);
    }

    pub fn can_edit(&self, now: i64) -> bool {
        self.from_me
            && self.has_server_id()
            && !self.deleted
            && self.media.is_none()
            && now - self.ts < EDIT_WINDOW
    }

    pub fn can_delete_for_everyone(&self, now: i64) -> bool {
        self.from_me && self.has_server_id() && !self.deleted && now - self.ts < REVOKE_WINDOW
    }

    /// One line for the chat list.
    pub fn summary(&self) -> String {
        if self.deleted {
            return localized(TextKey::MessageDeletedPreview);
        }
        let line = self.headline();
        if self.from_me {
            localized_with(TextKey::YouPrefix, line)
        } else {
            line
        }
    }

    /// The first line of its text, or what kind of media it is.
    pub fn headline(&self) -> String {
        match &self.media {
            Some(media) if self.text.is_empty() => {
                media_label(media.kind, media.seconds, media.file_name.as_deref())
            }
            _ => shown(self.text.lines().next().unwrap_or_default()),
        }
    }
}

impl Media {
    /// Pictures download by themselves when they are on screen; the rest wait for a click.
    pub fn is_picture(&self) -> bool {
        matches!(self.kind, MediaKind::Image | MediaKind::Sticker)
    }

    pub fn is_audio(&self) -> bool {
        matches!(self.kind, MediaKind::Voice | MediaKind::Audio)
    }
}

/// What to show for media without a text.
pub fn media_label(kind: MediaKind, seconds: u32, file_name: Option<&str>) -> String {
    match kind {
        MediaKind::Image => localized(TextKey::Photo),
        MediaKind::Video => localized(TextKey::Video),
        MediaKind::Gif => "GIF".into(),
        MediaKind::Audio => localized(TextKey::Audio),
        MediaKind::Voice => localized_with(
            TextKey::VoiceMessage,
            format!("{}:{:02}", seconds / 60, seconds % 60),
        ),
        MediaKind::Document => format!(
            "📄 {}",
            file_name.map_or_else(|| localized(TextKey::Document), str::to_string)
        ),
        MediaKind::Sticker => localized(TextKey::Sticker),
    }
}

/// Text that early versions stored instead of the media itself.
pub fn is_media_placeholder(text: &str) -> bool {
    ["🎤", "🎵", "📷", "🎥", "📄", "🎞"]
        .iter()
        .any(|p| text.starts_with(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(json: serde_json::Value) -> Msg {
        let mut m =
            serde_json::json!({"id": "a", "from_me": false, "sender": null, "text": "", "ts": 0});
        m.as_object_mut()
            .unwrap()
            .extend(json.as_object().unwrap().clone());
        serde_json::from_value(m).unwrap()
    }

    #[test]
    fn the_chat_list_summarises_the_last_message() {
        let voice = serde_json::json!({"kind": "Voice", "mime": "audio/ogg", "seconds": 65});
        let summary = |json| msg(json).summary();
        assert_eq!(summary(serde_json::json!({"text": "one\ntwo"})), "one");
        assert_eq!(
            summary(serde_json::json!({"text": "hi", "from_me": true})),
            "You: hi"
        );
        assert_eq!(
            summary(serde_json::json!({"media": voice})),
            "🎤 Voice message (1:05)"
        );
        assert_eq!(
            summary(serde_json::json!({"deleted": true})),
            "🚫 Message deleted"
        );
        let photo = serde_json::json!({"kind": "Image", "mime": "image/jpeg"});
        let photo = msg(serde_json::json!({"text": "one\ntwo", "from_me": true, "media": photo}));
        assert_eq!(photo.summary(), "You: one");
        // The reply bar already says who wrote it.
        assert_eq!(photo.headline(), "one");
    }

    #[test]
    fn a_sent_text_can_be_edited_for_15_minutes() {
        let mine = msg(serde_json::json!({"from_me": true}));
        assert!(mine.can_edit(15 * 60 - 1));
        assert!(!mine.can_edit(15 * 60));
        assert!(!msg(serde_json::json!({})).can_edit(1));
        assert!(!msg(serde_json::json!({"from_me": true, "id": "local-1"})).can_edit(1));
        assert!(!msg(serde_json::json!({"from_me": true, "deleted": true})).can_edit(1));
        let media = serde_json::json!({"kind": "Image", "mime": "image/jpeg"});
        let photo = msg(serde_json::json!({"from_me": true, "media": media}));
        assert!(!photo.can_edit(1) && photo.can_delete_for_everyone(1));
    }

    #[test]
    fn a_sent_message_can_be_deleted_for_everyone_for_60_hours() {
        let mine = msg(serde_json::json!({"from_me": true}));
        assert!(mine.can_delete_for_everyone(60 * 3600 - 1));
        assert!(!mine.can_delete_for_everyone(60 * 3600));
        assert!(!msg(serde_json::json!({})).can_delete_for_everyone(1));
    }
}
