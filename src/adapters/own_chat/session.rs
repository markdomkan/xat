//! What lets this computer in without asking for the password again.

use super::super::storage::Folder;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize)]
pub struct Session {
    pub name: String,
    /// Whoever has it can read and write as the user.
    pub token: String,
}

pub struct SessionFile(PathBuf);

impl SessionFile {
    pub fn new(folder: &Folder) -> Self {
        Self(folder.file("session.json"))
    }

    pub fn load(&self) -> Option<Session> {
        serde_json::from_slice(&std::fs::read(&self.0).ok()?).ok()
    }

    pub fn save(&self, session: &Session) {
        let saved = serde_json::to_vec(session)
            .map_err(std::io::Error::from)
            .and_then(|json| std::fs::write(&self.0, json));
        if let Err(e) = saved {
            log::error!("the session is not saved, so the user will have to log in again: {e}");
        }
    }

    pub fn delete(&self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
