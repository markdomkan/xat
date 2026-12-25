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
        copy: "copy.json".into(),
    };
    let (mut st, repository) = started(FakeRepository {
        load_error: Mutex::new(Some(error)),
        ..Default::default()
    });
    assert!(st.toast.as_deref().unwrap().contains("copy.json"));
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
