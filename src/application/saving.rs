//! Keeping the chats between runs.

use super::AppState;
use super::commands::Shared;
use super::ports::{ChatRepository, LoadError};
use crate::domain::Ids;
use crate::texts::{TextKey, localized, localized_with};
use std::sync::Arc;
use std::time::Duration;

const SAVE_EVERY: Duration = Duration::from_secs(3);

/// Where the chats are saved. By default nowhere: they only stay in memory.
#[derive(Default)]
pub struct Saving {
    repository: Option<Arc<dyn ChatRepository>>,
    /// The saved chats could be neither read nor copied, so saving would lose them.
    blocked: bool,
}

/// Save what changes from now on, every few seconds.
pub fn keep_saved(state: Shared) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(SAVE_EVERY);
            state.lock().unwrap().save();
        }
    });
}

impl AppState {
    pub fn load(repository: Arc<dyn ChatRepository>, ids: &'static dyn Ids) -> Self {
        let mut state = Self::default();
        match repository.load() {
            Ok(chats) => state.data = chats,
            Err(e) => {
                log::error!("{e}");
                state.saving.blocked = matches!(e, LoadError::Unreadable(_));
                state.toast = Some(match e {
                    LoadError::Damaged { copy } => localized_with(TextKey::ChatsDamaged, copy),
                    LoadError::Unreadable(_) => localized(TextKey::ChatsUnreadable),
                });
            }
        }
        state.data.ids = ids;
        state.saving.repository = Some(repository);
        state
    }

    pub fn save(&mut self) {
        let Some(repository) = &self.saving.repository else {
            return;
        };
        if !self.data.dirty || self.saving.blocked {
            return;
        }
        // On an error `dirty` stays set, so the next save tries again.
        match repository.save(&self.data) {
            Ok(()) => self.data.saved(),
            Err(e) => log::error!("{e}"),
        }
    }
}

impl Saving {
    /// Delete everything, and start again from nothing.
    pub fn clear(self) -> Self {
        if let Some(Err(e)) = self.repository.as_ref().map(|r| r.clear()) {
            log::error!("{e}");
        }
        Self {
            blocked: false,
            ..self
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/saving.rs"]
mod tests;
