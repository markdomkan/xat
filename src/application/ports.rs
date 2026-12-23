//! What the application needs from the outside. The adapters implement these traits, and the
//! tests replace them with fakes.

use crate::domain::{Chats, Media, MediaKind};
use std::future::Future;
use std::path::{Path, PathBuf};

/// Keeps the chats between runs.
pub trait ChatRepository: Send + Sync {
    /// The saved chats, or nothing on the first run.
    fn load(&self) -> Result<Chats, LoadError>;
    fn save(&self, chats: &Chats) -> Result<(), SaveError>;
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

/// The linked WhatsApp account.
pub trait WhatsApp: Send + Sync {
    /// Unlink this computer and end the session, even when the phone can't be told (offline).
    fn log_out(&self) -> impl Future<Output = ()> + Send;

    /// Send a text, with the preview `card` of its link if there is one. Returns the message id.
    fn send_text(
        &self,
        chat: &str,
        text: &str,
        mentions: &[String],
        reply_to: Option<&ReplyTo>,
        card: Option<&Fetched>,
    ) -> impl Future<Output = Result<String, WhatsAppError>> + Send;

    fn send_media(
        &self,
        chat: &str,
        file: &Outgoing,
        caption: &str,
        mentions: &[String],
        reply_to: Option<&ReplyTo>,
    ) -> impl Future<Output = Result<SentMedia, WhatsAppError>> + Send;

    fn edit(
        &self,
        chat: &str,
        id: &str,
        text: &str,
        mentions: &[String],
    ) -> impl Future<Output = Result<(), WhatsAppError>> + Send;

    /// React to a message with an emoji; an empty one removes the reaction.
    fn react(
        &self,
        target: &ReactionTarget,
        emoji: &str,
    ) -> impl Future<Output = Result<(), WhatsAppError>> + Send;

    fn delete_for_everyone(
        &self,
        chat: &str,
        id: &str,
    ) -> impl Future<Output = Result<(), WhatsAppError>> + Send;

    /// Delete it on the other devices of this account.
    fn delete_for_me(
        &self,
        chat: &str,
        id: &str,
        from_me: bool,
        sender: Option<&str>,
        ts: i64,
    ) -> impl Future<Output = Result<(), WhatsAppError>> + Send;

    /// `sender` is needed in groups.
    fn mark_read(
        &self,
        chat: &str,
        sender: Option<&str>,
        ids: &[String],
    ) -> impl Future<Output = Result<(), WhatsAppError>> + Send;

    /// Ask the phone to resend `count` messages older than `anchor`.
    fn request_history(
        &self,
        chat: &str,
        anchor: &HistoryAnchor,
        count: i32,
    ) -> impl Future<Output = Result<(), WhatsAppError>> + Send;

    fn download(
        &self,
        media: &Media,
    ) -> impl Future<Output = Result<Vec<u8>, DownloadError>> + Send;

    /// Ask the phone to upload expired media again. Returns the media with its new location,
    /// or an error for the user.
    fn reupload(
        &self,
        expired: &ExpiredMedia<'_>,
    ) -> impl Future<Output = Result<Media, WhatsAppError>> + Send;

    /// Whether others see the user as online. Lasts until the connection ends.
    fn set_online(&self, online: bool) -> impl Future<Output = Result<(), WhatsAppError>> + Send;

    /// Whether WhatsApp tells us when this person comes online or leaves. It only does while the
    /// user is online too. Asking again gets their current state again.
    fn set_following(
        &self,
        jid: &str,
        following: bool,
    ) -> impl Future<Output = Result<(), WhatsAppError>> + Send;

    fn profile_picture(
        &self,
        jid: &str,
    ) -> impl Future<Output = Result<Option<Vec<u8>>, WhatsAppError>> + Send;
}

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct WhatsAppError(pub String);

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
    /// The LID form of the chat, when it is a DM stored under the phone number.
    pub chat_lid: Option<&'a str>,
    pub from_me: bool,
    pub sender: Option<&'a str>,
    pub media: &'a Media,
}
