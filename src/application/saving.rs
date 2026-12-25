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
mod tests {
    use super::*;
    use crate::application::ports::SaveError;
    use crate::domain::Chats;
    use crate::testing::{TestIds, chats};
    use std::sync::Mutex;

    /// Answers `load` with an error, and fails the first `failures` saves.
    #[derive(Default)]
    struct FakeRepository {
        load_error: Mutex<Option<LoadError>>,
        failures: Mutex<u32>,
        saves: Mutex<u32>,
    }

    impl ChatRepository for FakeRepository {
        fn load(&self) -> Result<Chats, LoadError> {
            self.load_error
                .lock()
                .unwrap()
                .take()
                .map_or(Ok(chats()), Err)
        }

        fn save(&self, _: &Chats) -> Result<(), SaveError> {
            let mut failures = self.failures.lock().unwrap();
            if *failures > 0 {
                *failures -= 1;
                return Err(SaveError("disk full".into()));
            }
            *self.saves.lock().unwrap() += 1;
            Ok(())
        }

        fn clear(&self) -> Result<(), SaveError> {
            Ok(())
        }
    }

    fn started(repository: FakeRepository) -> (AppState, Arc<FakeRepository>) {
        let repository = Arc::new(repository);
        (AppState::load(repository.clone(), &TestIds), repository)
    }

    #[test]
    fn saves_only_when_something_changed() {
        let (mut st, repository) = started(FakeRepository::default());
        st.save();
        st.data.dirty = true;
        st.save();
        st.save();
        assert_eq!(*repository.saves.lock().unwrap(), 1);
    }

    #[test]
    fn a_failed_save_is_tried_again() {
        let (mut st, repository) = started(FakeRepository {
            failures: Mutex::new(1),
            ..Default::default()
        });
        st.data.dirty = true;
        st.save();
        assert!(st.data.dirty);
        st.save();
        assert!(!st.data.dirty);
        assert_eq!(*repository.saves.lock().unwrap(), 1);
    }

    #[test]
    fn damaged_chats_are_reported_and_saving_goes_on() {
        let error = LoadError::Damaged {
            copy: "copy.db".into(),
        };
        let (mut st, repository) = started(FakeRepository {
            load_error: Mutex::new(Some(error)),
            ..Default::default()
        });
        assert!(st.toast.as_deref().unwrap().contains("copy.db"));
        st.data.dirty = true;
        st.save();
        assert_eq!(*repository.saves.lock().unwrap(), 1);
    }

    #[test]
    fn unreadable_chats_are_never_saved_over_until_logout() {
        let (mut st, repository) = started(FakeRepository {
            load_error: Mutex::new(Some(LoadError::Unreadable("denied".into()))),
            ..Default::default()
        });
        assert!(st.toast.as_deref().unwrap().contains("will not be saved"));
        st.data.dirty = true;
        st.save();
        assert_eq!(*repository.saves.lock().unwrap(), 0);
        st.clear();
        st.save();
        assert_eq!(*repository.saves.lock().unwrap(), 1);
    }
}
