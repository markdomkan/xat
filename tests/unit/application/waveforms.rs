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
