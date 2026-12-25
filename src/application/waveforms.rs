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
mod tests {
    use super::*;
    use crate::domain::MediaKind;
    use crate::testing::media;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Counts the files it listens to.
    #[derive(Default)]
    struct FakeAudio(AtomicUsize);

    impl ports::Waveforms for FakeAudio {
        fn of_file(&self, _path: &str) -> Option<Vec<u8>> {
            self.0.fetch_add(1, Ordering::Relaxed);
            Some(vec![7])
        }
    }

    #[test]
    fn the_one_in_the_message_goes_first() {
        let waveforms = Waveforms::new(|_| Some(vec![1]), Arc::new(FakeAudio::default()));
        assert_eq!(waveforms.of("a", &media(MediaKind::Voice)), [1]);
    }

    #[test]
    fn the_file_is_listened_to_once_when_it_arrives() {
        let audio = Arc::new(FakeAudio::default());
        let waveforms = Waveforms::new(|_| None, audio.clone());
        let mut voice = media(MediaKind::Voice);
        assert!(waveforms.of("a", &voice).is_empty());
        voice.local = Some("/files/a".into());
        assert_eq!(waveforms.of("a", &voice), [7]);
        assert_eq!(waveforms.of("a", &voice), [7]);
        assert_eq!(audio.0.load(Ordering::Relaxed), 1);
    }
}
