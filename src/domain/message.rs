//! A message and the rules that only depend on it.

use super::people::People;
use super::reaction::Reaction;
use crate::texts::{TextKey, localized, localized_with, says_not_sent, shown};
use std::time::Duration;

/// Ids of messages that are not sent yet start with this.
const TEMPORARY_ID: &str = "local-";

#[derive(Debug, Clone, Default)]
pub struct Message {
    pub id: String,
    pub from_me: bool,
    /// Who wrote it, in groups.
    pub sender_id: Option<String>,
    /// How they call themselves, for when they have no better name.
    pub sender_name: Option<String>,
    pub text: String,
    /// The people tagged in `text` with `@` (see `mention`).
    pub mentions: Vec<String>,
    /// Unix seconds.
    pub ts: i64,
    pub media: Option<Media>,
    pub edited: bool,
    pub deleted: bool,
    /// It could not be read: `text` only says so until a readable copy arrives.
    pub waiting: bool,
    /// The message this one replies to, as quoted inside it.
    pub quote: Option<Quote>,
    /// Preview card of the first link in the text, as the sender's app built it.
    pub link: Option<LinkPreview>,
    /// Includes the removed ones (see `Reaction::emoji`).
    pub reactions: Vec<Reaction>,
}

/// The card of a link. It comes inside the message, so who receives it never contacts the site.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LinkPreview {
    /// The link as it appears in the text.
    pub url: String,
    pub title: String,
    pub description: String,
    /// Thumbnail on disk, if there is one.
    pub thumb: Option<String>,
    /// The thumbnail is landscape (shown as a banner above the title).
    pub wide: bool,
}

/// Copy of a quoted message carried inside a reply, so the quote shows even when the original is
/// not in the local history.
#[derive(Debug, Clone, Default)]
pub struct Quote {
    /// Id of the quoted message.
    pub id: String,
    /// Who wrote the quoted message.
    pub sender_id: Option<String>,
    /// Text or caption of the quoted message.
    pub text: String,
    pub mentions: Vec<String>,
    pub kind: Option<MediaKind>,
    pub seconds: u32,
    pub file_name: Option<String>,
    /// Thumbnail of quoted media on disk.
    pub thumb: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKind {
    Image,
    Video,
    Gif,
    Audio,
    Voice,
    Document,
    Sticker,
}

#[derive(Debug, Clone)]
pub struct Media {
    pub kind: MediaKind,
    pub mime: String,
    pub file_name: Option<String>,
    pub size: u64,
    pub width: u32,
    pub height: u32,
    pub seconds: u32,
    /// What the channel needs to download the file later. Only the channel can read it.
    pub source: String,
    /// Path of the thumbnail on disk, if the message carried one.
    pub thumb: Option<String>,
    /// Path of the downloaded (or sent) file on disk.
    pub local: Option<String>,
    /// What is said in it, if the user asked for it.
    pub transcript: Option<String>,
}

impl Message {
    /// An id for a message until the channel gives it the final one.
    pub fn temporary_id(unique: i64) -> String {
        format!("{TEMPORARY_ID}{unique}")
    }

    /// The channel has accepted it (or sent it to us), so it has its final id.
    pub fn is_sent(&self) -> bool {
        !self.id.starts_with(TEMPORARY_ID)
    }

    /// It is on its way: neither sent nor refused.
    pub fn is_sending(&self) -> bool {
        !self.is_sent() && !says_not_sent(&self.text)
    }

    pub fn can_reply(&self) -> bool {
        self.is_sent() && !self.deleted
    }

    pub fn can_react(&self) -> bool {
        self.is_sent() && !self.deleted && !self.waiting
    }

    /// Whether its text can be changed, in a channel that allows it for this `window` after
    /// sending it.
    pub fn can_edit(&self, now: i64, window: Duration) -> bool {
        self.media.is_none() && self.is_ours_within(now, window)
    }

    /// The same, for deleting it for everyone.
    pub fn can_delete_for_everyone(&self, now: i64, window: Duration) -> bool {
        self.is_ours_within(now, window)
    }

    fn is_ours_within(&self, now: i64, window: Duration) -> bool {
        self.from_me && self.is_sent() && !self.deleted && now - self.ts < window.as_secs() as i64
    }

    /// Our own reaction, also if it was removed.
    pub fn my_reaction(&self) -> Option<&Reaction> {
        self.reactions.iter().find(|r| r.sender_id.is_none())
    }

    /// Put our own reaction, or none, whatever there was before.
    pub fn set_my_reaction(&mut self, reaction: Option<Reaction>) {
        self.reactions.retain(|r| r.sender_id.is_some());
        self.reactions.extend(reaction);
    }

    /// Replace the previous reaction of the same person, unless this one is older. Returns whether
    /// it changed anything.
    pub(super) fn add_reaction(&mut self, mut new: Reaction, people: &People) -> bool {
        new.sender_id = new.sender_id.map(|id| people.canonical(&id));
        let same_person = |old: &Reaction| {
            old.sender_id.as_deref().map(|id| people.canonical(id)) == new.sender_id
        };
        let is_late = |old: &Reaction| old.ts > new.ts || *old == new;
        let is_known = |old: &Reaction| same_person(old) && is_late(old);
        if self.deleted || self.reactions.iter().any(is_known) {
            return false;
        }
        self.reactions.retain(|old| !same_person(old));
        self.reactions.push(new);
        true
    }

    /// Take what this message lacks from another copy of it.
    pub(super) fn fill_in(&mut self, copy: Self, people: &People) {
        if self.deleted {
            return;
        }
        self.quote = self.quote.take().or(copy.quote);
        self.link = self.link.take().or(copy.link);
        if self.mentions.is_empty() && !self.edited {
            self.mentions = copy.mentions;
        }
        for reaction in copy.reactions {
            self.add_reaction(reaction, people);
        }
        if self.media.is_none() && copy.media.is_some() {
            // The first versions only kept a placeholder: the copy brings the media and its text.
            if is_media_placeholder(&self.text) {
                self.text = copy.text;
            }
            self.media = copy.media;
        }
    }

    /// The readable copy of a message that could not be read arrived.
    pub(super) fn become_readable(&mut self, copy: Self, people: &People) {
        let reactions = std::mem::replace(self, copy).reactions;
        for reaction in reactions {
            self.add_reaction(reaction, people);
        }
    }

    /// Deleted for everyone: only the notice that it existed stays.
    pub(super) fn delete(&mut self) {
        self.deleted = true;
        self.waiting = false;
        self.text.clear();
        self.mentions.clear();
        self.media = None;
        self.quote = None;
        self.link = None;
        self.reactions.clear();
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
                media.kind.label(media.seconds, media.file_name.as_deref())
            }
            _ => shown(self.text.lines().next().unwrap_or_default()),
        }
    }
}

impl Quote {
    /// The quote of a message, whose author replies name as `sender_id`.
    pub fn of(original: &Message, sender_id: Option<String>) -> Self {
        let media = original.media.as_ref();
        Self {
            id: original.id.clone(),
            sender_id,
            text: original.text.clone(),
            mentions: original.mentions.clone(),
            kind: media.map(|m| m.kind),
            seconds: media.map_or(0, |m| m.seconds),
            file_name: media.and_then(|m| m.file_name.clone()),
            thumb: media.and_then(|m| m.thumb.clone()),
        }
    }

    /// What kind of media it is, if it is one.
    pub fn media_label(&self) -> Option<String> {
        let kind = self.kind?;
        Some(kind.label(self.seconds, self.file_name.as_deref()))
    }
}

impl Media {
    /// Media of which only this is known.
    pub fn new(kind: MediaKind, mime: &str) -> Self {
        Self {
            kind,
            mime: mime.to_string(),
            file_name: None,
            size: 0,
            width: 0,
            height: 0,
            seconds: 0,
            source: String::new(),
            thumb: None,
            local: None,
            transcript: None,
        }
    }

    /// Pictures download by themselves when they are on screen; the rest wait for a click.
    pub fn is_picture(&self) -> bool {
        matches!(self.kind, MediaKind::Image | MediaKind::Sticker)
    }

    pub fn is_audio(&self) -> bool {
        matches!(self.kind, MediaKind::Voice | MediaKind::Audio)
    }
}

impl MediaKind {
    /// What to show for media without a text.
    fn label(self, seconds: u32, file_name: Option<&str>) -> String {
        match self {
            Self::Image => localized(TextKey::Photo),
            Self::Video => localized(TextKey::Video),
            Self::Gif => "GIF".into(),
            Self::Audio => localized(TextKey::Audio),
            Self::Voice => localized_with(
                TextKey::VoiceMessage,
                format!("{}:{:02}", seconds / 60, seconds % 60),
            ),
            Self::Document => format!(
                "📄 {}",
                file_name.map_or_else(|| localized(TextKey::Document), str::to_string)
            ),
            Self::Sticker => localized(TextKey::Sticker),
        }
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
    use crate::testing::{media, message, mine, with_media};

    const MINUTE: Duration = Duration::from_secs(60);

    #[test]
    fn the_chat_list_summarises_the_last_message() {
        let text = |text: &str| Message {
            text: text.into(),
            ..message("a", 1)
        };
        assert_eq!(text("one\ntwo").summary(), "one");
        let ours = Message {
            from_me: true,
            ..text("hi")
        };
        assert_eq!(ours.summary(), "You: hi");
        let mut voice = with_media("a", MediaKind::Voice);
        voice.media.as_mut().unwrap().seconds = 65;
        assert_eq!(voice.summary(), "🎤 Voice message (1:05)");
        let deleted = Message {
            deleted: true,
            ..text("")
        };
        assert_eq!(deleted.summary(), "🚫 Message deleted");
    }

    #[test]
    fn the_caption_of_a_photo_goes_before_its_kind() {
        let photo = Message {
            text: "one\ntwo".into(),
            from_me: true,
            ..with_media("a", MediaKind::Image)
        };
        assert_eq!(photo.summary(), "You: one");
        // The reply bar already says who wrote it.
        assert_eq!(photo.headline(), "one");
    }

    #[test]
    fn a_sent_text_can_be_edited_for_a_while() {
        assert!(mine("a", 0).can_edit(59, MINUTE));
        assert!(!mine("a", 0).can_edit(60, MINUTE));
        assert!(!message("a", 0).can_edit(1, MINUTE));
        assert!(!mine(&Message::temporary_id(1), 0).can_edit(1, MINUTE));
        let deleted = Message {
            deleted: true,
            ..mine("a", 0)
        };
        assert!(!deleted.can_edit(1, MINUTE));
        let photo = Message {
            media: Some(media(MediaKind::Image)),
            ..mine("a", 0)
        };
        assert!(!photo.can_edit(1, MINUTE) && photo.can_delete_for_everyone(1, MINUTE));
    }

    #[test]
    fn a_sent_message_can_be_deleted_for_everyone_for_a_while() {
        assert!(mine("a", 0).can_delete_for_everyone(59, MINUTE));
        assert!(!mine("a", 0).can_delete_for_everyone(60, MINUTE));
        assert!(!message("a", 0).can_delete_for_everyone(1, MINUTE));
    }

    #[test]
    fn a_message_that_failed_is_not_on_its_way() {
        let mut sending = mine(&Message::temporary_id(1), 0);
        assert!(sending.is_sending());
        sending.text = crate::texts::not_sent_notice("offline");
        assert!(!sending.is_sending());
        assert!(!mine("a", 0).is_sending());
    }
}
