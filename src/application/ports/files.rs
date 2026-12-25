use crate::domain::{Media, MediaKind, Recording};
use std::path::{Path, PathBuf};

/// Reads the files the user sends and keeps the ones that arrive. Blocking.
pub trait MediaFiles: Send + Sync {
    /// Read a file and get it ready to send (big photos are reduced).
    fn prepare(&self, path: &Path) -> Result<OutgoingFile, FileError>;
    fn encode_voice(&self, recording: &Recording) -> Result<OutgoingFile, FileError>;
    /// Keep the file of message `id`. Returns its path.
    fn save(&self, id: &str, media: &Media, data: &[u8]) -> Result<String, FileError>;
    fn save_thumbnail(&self, id: &str, jpeg: &[u8]) -> Result<String, FileError>;

    fn picture(&self, id: &str) -> SavedPicture;
    /// Keep a profile picture, or remember that there is none. Returns its path.
    fn save_picture(&self, id: &str, jpeg: Option<&[u8]>) -> Result<Option<String>, FileError>;
    fn forget_picture(&self, id: &str);
}

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct FileError(pub String);

/// What is known about someone's profile picture without asking the channel.
#[derive(Debug, Clone, PartialEq)]
pub enum SavedPicture {
    Recent(String),
    /// Worth showing only if a new one can't be fetched.
    Old(String),
    /// The channel said recently that there is none.
    NoPicture,
    Unknown,
}

/// A file ready to send: its bytes and what we know about it.
pub struct OutgoingFile {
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

impl OutgoingFile {
    /// What the message says of it.
    pub fn media(&self) -> Media {
        Media {
            file_name: (self.kind == MediaKind::Document).then(|| self.file_name.clone()),
            size: self.data.len() as u64,
            width: self.width,
            height: self.height,
            seconds: self.seconds,
            ..Media::new(self.kind, &self.mime)
        }
    }
}
