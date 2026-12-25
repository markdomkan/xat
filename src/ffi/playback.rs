//! Listening to the audios of the messages.

use super::XatCore;
use crate::application::opening::AfterDownload;

#[derive(uniffi::Record, Clone, Default)]
pub struct PlaybackState {
    pub playing_id: Option<String>,
    pub paused: bool,
    pub position: f64,
    pub duration: f64,
}

impl XatCore {
    fn is_playing(&self, id: &str) -> bool {
        self.player.now().id.as_deref() == Some(id)
    }
}

#[uniffi::export]
impl XatCore {
    /// Play an audio message, downloading it first if needed. If it is the one playing, pause
    /// it or go on.
    pub fn play_or_pause(&self, chat: String, id: String) {
        if self.is_playing(&id) {
            self.player.toggle_pause();
        } else {
            self.with_file(&chat, id, AfterDownload::Play { from: 0.0 });
        }
    }

    /// Play an audio message from a fraction (0..=1) of its length.
    pub fn play_from(&self, chat: String, id: String, fraction: f64) {
        let from = fraction as f32;
        if !self.is_playing(&id) {
            self.with_file(&chat, id, AfterDownload::Play { from });
            return;
        }
        self.player.seek(from);
        if self.player.now().paused {
            self.player.toggle_pause();
        }
    }

    pub fn playback(&self) -> PlaybackState {
        let now = self.player.now();
        PlaybackState {
            playing_id: now.id,
            paused: now.paused,
            position: now.position.into(),
            duration: now.duration.into(),
        }
    }
}
