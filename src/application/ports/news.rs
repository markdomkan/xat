use crate::domain::{ReleaseNotes, Version};

/// Where the notes of each version of Xat are published. Blocking.
pub trait PublishedNotes: Send + Sync {
    fn fetch(&self) -> Result<Vec<ReleaseNotes>, NotesError>;
}

/// The last version whose notes the user has seen. It outlives the accounts.
pub trait SeenVersion: Send + Sync {
    fn read(&self) -> Option<Version>;
    fn write(&self, version: Version);
}

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct NotesError(pub String);
