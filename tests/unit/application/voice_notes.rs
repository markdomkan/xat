use super::*;
use crate::testing::FakePlayer;
use std::sync::atomic::{AtomicBool, Ordering};

/// Each take lasts a second, unless it is unplugged.
#[derive(Default)]
struct FakeMicrophone {
    unplugged: AtomicBool,
}

struct FakeTake;

impl Microphone for FakeMicrophone {
    fn record(&self) -> Result<Box<dyn Take>, RecordingError> {
        if self.unplugged.load(Ordering::Relaxed) {
            return Err(RecordingError("no microphone".into()));
        }
        Ok(Box::new(FakeTake))
    }
}

impl Take for FakeTake {
    fn seconds(&self) -> f64 {
        1.0
    }

    fn level(&self) -> f32 {
        0.5
    }

    fn finish(self: Box<Self>) -> Result<Recording, RecordingError> {
        Ok(Recording {
            samples: vec![0.0; 10],
            rate: 10,
        })
    }
}

struct Studio {
    microphone: Arc<FakeMicrophone>,
    player: Arc<FakePlayer>,
    notes: VoiceNotes,
}

fn studio() -> Studio {
    let microphone = Arc::new(FakeMicrophone::default());
    let player = Arc::new(FakePlayer::default());
    Studio {
        notes: VoiceNotes::new(microphone.clone(), player.clone()),
        microphone,
        player,
    }
}

#[test]
fn a_note_grows_with_each_take() {
    let notes = studio().notes;
    assert_eq!(notes.state(), NoteState::default());
    notes.record().unwrap();
    let recording = NoteState {
        active: true,
        paused: false,
        seconds: 1.0,
        level: 0.5,
    };
    assert_eq!(notes.state(), recording);
    notes.pause().unwrap();
    notes.record().unwrap();
    assert_eq!(notes.state().seconds, 2.0);
    assert_eq!(notes.finish().unwrap().unwrap().seconds(), 2.0);
    assert!(notes.finish().is_none());
}

#[test]
fn a_paused_note_can_be_listened_to() {
    let Studio { notes, player, .. } = studio();
    notes.record().unwrap();
    notes.toggle_preview();
    assert!(!notes.is_previewing());
    notes.pause().unwrap();
    notes.preview_from(0.5);
    notes.toggle_preview();
    assert!(notes.is_previewing());
    let listened = ["stop", "recording of 1 s", "go to 0.5", "pause or go on"];
    assert_eq!(player.orders(), listened);
    // The microphone would hear it.
    notes.record().unwrap();
    assert!(!notes.is_previewing());
}

#[test]
fn a_paused_note_is_not_lost_with_the_microphone() {
    let studio = studio();
    studio.notes.record().unwrap();
    studio.notes.pause().unwrap();
    studio.microphone.unplugged.store(true, Ordering::Relaxed);
    assert!(studio.notes.record().is_err());
    assert!(studio.notes.state().paused);
    assert_eq!(studio.notes.finish().unwrap().unwrap().seconds(), 1.0);
}

#[test]
fn a_discarded_note_is_gone() {
    let notes = studio().notes;
    notes.record().unwrap();
    notes.discard();
    assert_eq!(notes.state(), NoteState::default());
    assert!(notes.finish().is_none());
}
