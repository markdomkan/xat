//! What the application needs from the outside. The adapters implement these traits, and the
//! tests replace them with fakes.

use crate::domain::Chats;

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
