//! Recording a voice note.

use super::XatCore;
use crate::application::commands::{Command, Draft};

#[derive(uniffi::Record, Clone, Default)]
pub struct RecordingState {
    /// A voice note is being composed (recording or paused).
    pub active: bool,
    pub paused: bool,
    /// The user is listening to it, or was and paused: `playback` says how far it is.
    pub previewing: bool,
    pub seconds: f64,
    /// Microphone level 0..1 while recording.
    pub level: f32,
}

/// Those that return a text return an error for the user.
#[uniffi::export]
impl XatCore {
    /// Start a new voice note, or resume a paused one (appending).
    pub fn voice_record(&self) -> Option<String> {
        self.voice.record().err()
    }

    /// Stop the microphone so the note can be listened to.
    pub fn voice_pause(&self) -> Option<String> {
        self.voice.pause().err()
    }

    pub fn voice_preview_toggle(&self) {
        self.voice.toggle_preview();
    }

    /// Listen to the note from a fraction (0..=1) of its length.
    pub fn voice_preview_from(&self, fraction: f64) {
        self.voice.preview_from(fraction as f32);
    }

    pub fn voice_discard(&self) {
        self.voice.discard();
    }

    pub fn voice_send(&self, chat: String, reply_to: Option<String>) -> Option<String> {
        let (account, chat) = self.find(&chat)?;
        match self.voice.finish()? {
            Ok(recording) => {
                let caption = Draft {
                    chat: chat.to_string(),
                    reply_to,
                    ..Default::default()
                };
                account.send(Command::SendVoice { recording, caption });
                None
            }
            Err(e) => Some(e),
        }
    }

    pub fn voice_state(&self) -> RecordingState {
        let note = self.voice.state();
        RecordingState {
            active: note.active,
            paused: note.paused,
            previewing: self.voice.is_previewing(),
            seconds: note.seconds,
            level: note.level,
        }
    }
}
