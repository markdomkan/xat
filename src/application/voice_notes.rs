//! Recording a voice note: it can be paused, listened to and continued before it is sent.

use super::ports::{Microphone, Player, RecordingError, Take};
use crate::domain::Recording;
use crate::texts::{TextKey, localized, localized_with};
use std::sync::{Arc, Mutex};

/// What the player says is playing while the user listens to their note.
const PREVIEW_ID: &str = "voice-note-preview";
/// Anything shorter was a mistake.
const SHORTEST: f64 = 0.5;

pub struct VoiceNotes {
    microphone: Arc<dyn Microphone>,
    player: Arc<dyn Player>,
    note: Mutex<Option<Note>>,
}

/// The note being composed.
struct Note {
    /// What was recorded before the last pause.
    recorded: Option<Recording>,
    /// `None` while it is paused.
    take: Option<Box<dyn Take>>,
}

/// What the apps show of the note.
#[derive(Debug, Default, PartialEq)]
pub struct NoteState {
    pub active: bool,
    pub paused: bool,
    pub seconds: f64,
    /// How loud the microphone hears, from 0 to 1.
    pub level: f32,
}

impl VoiceNotes {
    pub fn new(microphone: Arc<dyn Microphone>, player: Arc<dyn Player>) -> Self {
        Self {
            microphone,
            player,
            note: Mutex::default(),
        }
    }

    /// Start a new note, or go on with a paused one. An error is for the user.
    pub fn record(&self) -> Result<(), String> {
        self.player.stop();
        let mut note = self.note.lock().unwrap();
        if note.as_ref().is_some_and(|n| n.take.is_some()) {
            return Ok(());
        }
        // If it fails, a paused note stays as it was.
        let take = Some(self.microphone.record().map_err(|e| e.to_string())?);
        let recorded = note.take().and_then(|n| n.recorded);
        *note = Some(Note { recorded, take });
        Ok(())
    }

    /// Stop the microphone so the note can be listened to. An error is for the user.
    pub fn pause(&self) -> Result<(), String> {
        let mut note = self.note.lock().unwrap();
        if let Some(composed) = note.take() {
            *note = Some(Note {
                recorded: Some(composed.finish().map_err(|e| failed(&e))?),
                take: None,
            });
        }
        Ok(())
    }

    /// Listen to a paused note, or stop listening for a moment.
    pub fn toggle_preview(&self) {
        if self.is_previewing() {
            self.player.toggle_pause();
        } else if let Some(recording) = self.paused() {
            self.player.play_recording(PREVIEW_ID, recording);
        }
    }

    /// Listen to the note from a fraction (0..=1) of its length.
    pub fn preview_from(&self, fraction: f32) {
        if !self.is_previewing() {
            self.toggle_preview();
        }
        self.player.seek(fraction);
    }

    pub fn is_previewing(&self) -> bool {
        self.player.now().id.as_deref() == Some(PREVIEW_ID)
    }

    fn paused(&self) -> Option<Recording> {
        let note = self.note.lock().unwrap();
        let paused = note.as_ref().filter(|n| n.take.is_none())?;
        paused.recorded.clone()
    }

    pub fn discard(&self) {
        self.player.stop();
        *self.note.lock().unwrap() = None;
    }

    /// The whole note, to send it. `None` if there is none; an error is for the user.
    pub fn finish(&self) -> Option<Result<Recording, String>> {
        self.player.stop();
        let note = self.note.lock().unwrap().take()?;
        Some(match note.finish() {
            Ok(recording) if recording.seconds() > SHORTEST => Ok(recording),
            Ok(_) => Err(localized(TextKey::RecordingTooShort)),
            Err(e) => Err(failed(&e)),
        })
    }

    pub fn state(&self) -> NoteState {
        let note = self.note.lock().unwrap();
        note.as_ref().map_or_default(Note::state)
    }
}

fn failed(error: &RecordingError) -> String {
    localized_with(TextKey::RecordingFailed, error.to_string())
}

impl Note {
    /// Everything recorded, before and after the pauses.
    fn finish(self) -> Result<Recording, RecordingError> {
        let last = self.take.map(Take::finish).transpose()?;
        match (self.recorded, last) {
            (Some(mut recorded), Some(last)) => {
                recorded.append(last);
                Ok(recorded)
            }
            (recorded, last) => recorded
                .or(last)
                .ok_or_else(|| RecordingError("nothing was recorded".into())),
        }
    }

    fn state(&self) -> NoteState {
        let before = self.recorded.as_ref().map_or(0.0, Recording::seconds);
        let take = self.take.as_ref();
        NoteState {
            active: true,
            paused: take.is_none(),
            seconds: before + take.map_or(0.0, |t| t.seconds()),
            level: take.map_or(0.0, |t| t.level()),
        }
    }
}

#[cfg(test)]
mod tests {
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
}
