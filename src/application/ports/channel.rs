use super::{LinkCard, Login, OutgoingFile};
use crate::domain::Media;
use async_trait::async_trait;
use std::time::Duration;

/// An account of a messaging service. This is all a channel needs: logging in and sending texts, and
/// its adapter connects and receives. Each other feature is a trait of its own, for the channels that
/// have it.
///
/// The ids it gives to messages are unique in the account. A service that counts them in each chat
/// needs an adapter that puts both together.
#[async_trait]
pub trait Channel: Send + Sync {
    fn login(&self) -> &dyn Login;

    /// Send a text, with the preview `card` of its link if there is one. Returns the message id.
    async fn send_text(
        &self,
        text: &OutgoingText<'_>,
        card: Option<&LinkCard>,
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
    pub reactions: bool,
    /// A chat can start with someone that the user writes by hand, as `Ids::written` reads it.
    pub new_chats: bool,
    /// How long after sending a message its text can be changed, if it can.
    pub edit_window: Option<Duration>,
    /// How long after sending a message it can be deleted for everyone, if it can.
    pub deletion_window: Option<Duration>,
}

/// Photos, videos, voice messages and other files.
#[async_trait]
pub trait Attachments: Send + Sync {
    async fn send_media(
        &self,
        file: &OutgoingFile,
        caption: &OutgoingText<'_>,
    ) -> Result<SentMedia, ChannelError>;

    async fn download(&self, media: &Media) -> Result<Vec<u8>, DownloadError>;

    /// Ask for expired media to be uploaded again. Returns the media with its new source, or an
    /// error for the user.
    async fn reupload(&self, expired: &ExpiredMedia<'_>) -> Result<Media, ChannelError>;
}

/// Change a message that was sent.
#[async_trait]
pub trait Edits: Send + Sync {
    /// `text` replaces the one of message `id`. It answers nothing: that does not change.
    async fn edit(&self, id: &str, text: &OutgoingText<'_>) -> Result<(), ChannelError>;
}

/// Delete messages.
#[async_trait]
pub trait Deletions: Send + Sync {
    async fn delete_for_everyone(&self, chat: &str, id: &str) -> Result<(), ChannelError>;

    /// Delete it on the other devices of this account.
    async fn delete_for_me(&self, message: &MessageRef) -> Result<(), ChannelError>;
}

/// React to messages with emojis.
#[async_trait]
pub trait Reactions: Send + Sync {
    /// React to a message with an emoji; an empty one removes the reaction.
    async fn react(&self, message: &MessageRef, emoji: &str) -> Result<(), ChannelError>;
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
    /// Ask for `count` messages older than `before`. They come later, like any other.
    async fn request_history(&self, before: &MessageRef, count: u32) -> Result<(), ChannelError>;
}

/// Who is online.
#[async_trait]
pub trait Presence: Send + Sync {
    /// Whether others see the user as online. Lasts until the connection ends.
    async fn set_online(&self, online: bool) -> Result<(), ChannelError>;

    /// Whether the channel tells us when this person comes online or leaves. It may only do so
    /// while the user is online too. Asking again gets their current state again.
    async fn set_following(&self, person: &str, following: bool) -> Result<(), ChannelError>;
}

/// Profile pictures.
#[async_trait]
pub trait Pictures: Send + Sync {
    /// The one of a chat or a person, as a JPEG.
    async fn profile_picture(&self, id: &str) -> Result<Option<Vec<u8>>, ChannelError>;
}

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct ChannelError(pub String);

#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    /// The service no longer has it, but it may be uploaded again.
    #[error("{0}")]
    Expired(String),
    #[error("{0}")]
    Failed(String),
}

/// What the user wrote, as it is sent.
#[derive(Debug, Clone, Copy)]
pub struct OutgoingText<'a> {
    pub chat: &'a str,
    pub text: &'a str,
    /// The people tagged in it.
    pub mentions: &'a [String],
    pub reply_to: Option<&'a ReplyTo>,
}

/// The message a reply answers.
#[derive(Debug, Clone)]
pub struct ReplyTo {
    pub id: String,
    /// Who wrote it.
    pub sender: Option<String>,
    pub text: String,
    pub mentions: Vec<String>,
    pub media: Option<Media>,
}

/// What a channel needs to find a message again.
#[derive(Debug, Clone, PartialEq)]
pub struct MessageRef {
    pub chat: String,
    pub id: String,
    pub from_me: bool,
    /// Who wrote it, if it is someone else's in a group.
    pub sender: Option<String>,
    /// Unix seconds.
    pub ts: i64,
}

#[derive(Debug, Clone)]
pub struct SentMedia {
    pub id: String,
    /// What is needed to download it later (`Media::source`).
    pub source: String,
}

/// The message whose media expired.
pub struct ExpiredMedia<'a> {
    pub message: &'a MessageRef,
    /// The other identifier of the person, when it is a chat with one.
    pub chat_alias: Option<&'a str>,
    pub media: &'a Media,
}
