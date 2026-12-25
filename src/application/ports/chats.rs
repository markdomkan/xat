use crate::domain::Chats;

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
