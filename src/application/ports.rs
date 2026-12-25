//! What the application needs from the outside. The adapters implement these traits, and the
//! tests replace them with fakes.

use crate::domain::{Chats, Media, MediaKind};
use async_trait::async_trait;
use std::path::{Path, PathBuf};

/// Keeps the chats between runs.
pub trait ChatRepository: Send + Sync {
    /// The saved chats, or nothing on the first run.
    fn load(&self) -> Result<Chats, LoadError>;
    /// Save the chats that changed and what goes with them.
    fn save(&self, chats: &Chats) -> Result<(), SaveError>;
    /// Delete them, also those that older versions left.
    fn clear(&self) -> Result<(), SaveError>;
}

#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    /// They can't be read, but a copy is safe, so saving again loses nothing.
    #[error("the saved chats are damaged; a copy was kept as {copy}")]
    Damaged { copy: String },
    /// They can be neither read nor copied: saving would destroy them.
    #[error("the saved chats can be neither read nor copied: {0}")]
    Unreadable(String),
}

#[derive(Debug, thiserror::Error)]
#[error("the chats could not be saved: {0}")]
pub struct SaveError(pub String);

/// Builds the preview card of a link. Blocking.
pub trait LinkPreviews: Send + Sync {
    fn fetch(&self, link: &str) -> Result<Fetched, PreviewError>;
}

/// A preview ready to attach to a message.
#[derive(Debug, Clone)]
pub struct Fetched {
    /// The link as it appears in the text.
    pub matched: String,
    pub title: String,
    pub description: String,
    /// Small JPEG sent inside the message (`jpeg_thumbnail`).
    pub thumb: Option<Vec<u8>>,
    /// Larger JPEG uploaded separately (`thumbnail_direct_path`), with its size.
    pub hq: Option<(Vec<u8>, u32, u32)>,
    /// The best thumbnail on disk, for the composer and the local copy of the message.
    pub thumb_path: Option<String>,
    /// The image is landscape (shown as a banner).
    pub wide: bool,
}

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct PreviewError(pub String);

/// Reads the files the user sends and keeps the ones that arrive. Blocking.
pub trait MediaFiles: Send + Sync {
    /// Read a file and get it ready to send (big photos are reduced).
    fn prepare(&self, path: &Path) -> Result<Outgoing, FileError>;
    fn encode_voice(&self, samples: &[f32], rate: u32) -> Result<Outgoing, FileError>;
    /// Keep the file of message `id`. Returns its path.
    fn save(&self, id: &str, media: &Media, data: &[u8]) -> Result<String, FileError>;
    fn save_thumbnail(&self, id: &str, jpeg: &[u8]) -> Result<String, FileError>;

    fn picture(&self, jid: &str) -> SavedPicture;
    /// Keep a profile picture, or remember that there is none. Returns its path.
    fn save_picture(&self, jid: &str, jpeg: Option<&[u8]>) -> Result<Option<String>, FileError>;
    fn forget_picture(&self, jid: &str);
}

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct FileError(pub String);

/// What is known about someone's profile picture without asking WhatsApp.
#[derive(Debug, Clone, PartialEq)]
pub enum SavedPicture {
    Recent(String),
    /// Worth showing only if a new one can't be fetched.
    Old(String),
    /// WhatsApp said recently that there is none.
    NoPicture,
    Unknown,
}

/// Prepared outgoing file: bytes to upload plus what we know about it.
pub struct Outgoing {
    /// The user's file, shown if the local copy can't be written.
    pub source: Option<PathBuf>,
    pub kind: MediaKind,
    pub mime: String,
    pub data: Vec<u8>,
    pub file_name: String,
    pub width: u32,
    pub height: u32,
    pub seconds: u32,
    pub thumbnail: Option<Vec<u8>>,
    pub waveform: Option<Vec<u8>>,
}

/// Plays the audio messages.
pub trait Player: Send + Sync {
    /// Start the file of message `id` at a fraction (0..=1) of its length. Returns at once.
    fn play(&self, id: &str, path: &str, from: f32);
}

/// Writes down what is said in an audio, on this computer.
pub trait Transcriber: Send + Sync {
    /// How many bytes it has to download before the first time.
    fn first_download(&self) -> Option<u64>;

    /// The text of the file, empty if nobody speaks. It takes a while, and tells `progress` when
    /// its step changes; it starts as `Writing`.
    fn transcribe(
        &self,
        audio: &str,
        progress: &dyn Fn(TranscriptionStep),
    ) -> Result<String, TranscriptionError>;
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TranscriptionStep {
    /// What it needs the first time.
    Downloading {
        percent: u8,
    },
    Writing,
}

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct TranscriptionError(pub String);

/// An account of a messaging service. This is all a channel needs: connecting and receiving are
/// up to its adapter. Each other feature is a trait of its own, for the channels that have it.
///
/// The ids it gives to messages are unique in the account. A service that counts them in each chat
/// needs an adapter that puts both together.
#[async_trait]
pub trait Channel: Send + Sync {
    /// Unlink this computer and end the session, even when the phone can't be told (offline).
    async fn log_out(&self);

    /// Send a text, with the preview `card` of its link if there is one. Returns the message id.
    async fn send_text(
        &self,
        chat: &str,
        text: &str,
        mentions: &[String],
        reply_to: Option<&ReplyTo>,
        card: Option<&Fetched>,
    ) -> Result<String, ChannelError>;

    fn attachments(&self) -> Option<&dyn Attachments> {
        None
    }

    fn edits(&self) -> Option<&dyn Edits> {
        None
    }

    fn deletions(&self) -> Option<&dyn Deletions> {
        None
    }

    fn reactions(&self) -> Option<&dyn Reactions> {
        None
    }

    fn read_receipts(&self) -> Option<&dyn ReadReceipts> {
        None
    }

    fn history(&self) -> Option<&dyn History> {
        None
    }

    fn presence(&self) -> Option<&dyn Presence> {
        None
    }

    fn pictures(&self) -> Option<&dyn Pictures> {
        None
    }
}

/// The features of a channel that the apps offer. They are known before it connects.
#[derive(Clone, Copy, Default)]
pub struct Features {
    pub attachments: bool,
    pub edits: bool,
    pub deletions: bool,
    pub reactions: bool,
}

/// Photos, videos, voice messages and other files.
#[async_trait]
pub trait Attachments: Send + Sync {
    async fn send_media(
        &self,
        chat: &str,
        file: &Outgoing,
        caption: &str,
        mentions: &[String],
        reply_to: Option<&ReplyTo>,
    ) -> Result<SentMedia, ChannelError>;

    async fn download(&self, media: &Media) -> Result<Vec<u8>, DownloadError>;

    /// Ask the phone to upload expired media again. Returns the media with its new location,
    /// or an error for the user.
    async fn reupload(&self, expired: &ExpiredMedia<'_>) -> Result<Media, ChannelError>;
}

/// Change a message that was sent.
#[async_trait]
pub trait Edits: Send + Sync {
    async fn edit(
        &self,
        chat: &str,
        id: &str,
        text: &str,
        mentions: &[String],
    ) -> Result<(), ChannelError>;
}

/// Delete messages.
#[async_trait]
pub trait Deletions: Send + Sync {
    async fn delete_for_everyone(&self, chat: &str, id: &str) -> Result<(), ChannelError>;

    /// Delete it on the other devices of this account.
    async fn delete_for_me(
        &self,
        chat: &str,
        id: &str,
        from_me: bool,
        sender: Option<&str>,
        ts: i64,
    ) -> Result<(), ChannelError>;
}

/// React to messages with emojis.
#[async_trait]
pub trait Reactions: Send + Sync {
    /// React to a message with an emoji; an empty one removes the reaction.
    async fn react(&self, target: &ReactionTarget, emoji: &str) -> Result<(), ChannelError>;
}

/// Say what was read.
#[async_trait]
pub trait ReadReceipts: Send + Sync {
    /// `sender` is needed in groups.
    async fn mark_read(
        &self,
        chat: &str,
        sender: Option<&str>,
        ids: &[String],
    ) -> Result<(), ChannelError>;
}

/// Ask for older messages.
#[async_trait]
pub trait History: Send + Sync {
    /// Ask the phone to resend `count` messages older than `anchor`.
    async fn request_history(
        &self,
        chat: &str,
        anchor: &HistoryAnchor,
        count: i32,
    ) -> Result<(), ChannelError>;
}

/// Who is online.
#[async_trait]
pub trait Presence: Send + Sync {
    /// Whether others see the user as online. Lasts until the connection ends.
    async fn set_online(&self, online: bool) -> Result<(), ChannelError>;

    /// Whether WhatsApp tells us when this person comes online or leaves. It only does while the
    /// user is online too. Asking again gets their current state again.
    async fn set_following(&self, jid: &str, following: bool) -> Result<(), ChannelError>;
}

/// Profile pictures.
#[async_trait]
pub trait Pictures: Send + Sync {
    async fn profile_picture(&self, jid: &str) -> Result<Option<Vec<u8>>, ChannelError>;
}

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct ChannelError(pub String);

#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    /// WhatsApp no longer has it, but the phone may upload it again.
    #[error("{0}")]
    Expired(String),
    #[error("{0}")]
    Failed(String),
}

/// The message a reply answers.
#[derive(Debug, Clone)]
pub struct ReplyTo {
    pub id: String,
    pub participant: Option<String>,
    pub text: String,
    pub mentions: Vec<String>,
    pub media: Option<Media>,
}

/// The message a reaction is for.
#[derive(Debug, Clone)]
pub struct ReactionTarget {
    pub chat: String,
    pub id: String,
    pub from_me: bool,
    /// Who wrote it, if it is someone else's in a group.
    pub participant: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SentMedia {
    pub id: String,
    /// What is needed to download it later (`Media::proto`).
    pub proto: String,
}

/// A known message, to ask for the ones before it.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryAnchor {
    pub id: String,
    pub from_me: bool,
    pub ts: i64,
}

/// The message whose media expired.
pub struct ExpiredMedia<'a> {
    pub id: &'a str,
    pub chat: &'a str,
    /// The other identifier of the person, when it is a chat with one.
    pub chat_alias: Option<&'a str>,
    pub from_me: bool,
    pub sender: Option<&'a str>,
    pub media: &'a Media,
}
