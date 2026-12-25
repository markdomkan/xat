//! The bars that show how loud an audio message is along its length.

use super::ports;
use crate::domain::Media;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// The waveform that a message of a channel carries, if any.
pub type CarriedWaveform = fn(&Media) -> Option<Vec<u8>>;

/// The ones of an account. Each is worked out once.
pub struct Waveforms {
    carried: CarriedWaveform,
    audio: Arc<dyn ports::Waveforms>,
    by_message: Mutex<HashMap<String, Vec<u8>>>,
}

impl Waveforms {
    pub fn new(carried: CarriedWaveform, audio: Arc<dyn ports::Waveforms>) -> Self {
        Self {
            carried,
            audio,
            by_message: Mutex::default(),
        }
    }

    /// Levels from 0 to 100, from the message or from its file. Empty when unknown.
    pub fn of(&self, id: &str, media: &Media) -> Vec<u8> {
        let mut known = self.by_message.lock().unwrap();
        if let Some(waveform) = known.get(id) {
            return waveform.clone();
        }
        let from_file = || self.audio.of_file(media.local.as_deref()?);
        let found = (self.carried)(media).or_else(from_file);
        if found.is_none() && media.local.is_none() {
            // Not downloaded yet: try again after the download.
            return Vec::new();
        }
        let waveform = found.unwrap_or_default();
        known.insert(id.to_string(), waveform.clone());
        waveform
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/waveforms.rs"]
mod tests;
