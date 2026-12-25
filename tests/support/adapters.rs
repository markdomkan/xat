//! Stand-ins for the adapters that all the channels share.

use super::state;
use crate::application::commands::{Context, Tools};
use crate::application::ports::*;
use crate::domain::{LinkPreview, Media, Recording};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

pub fn context() -> Context {
    Context::new(Arc::new(Mutex::new(state())), tools(), Arc::new(|| {}))
}

pub fn context_with(player: Arc<FakePlayer>) -> Context {
    let tools = Tools { player, ..tools() };
    Context { tools, ..context() }
}

pub fn tools() -> Tools {
    Tools {
        links: Arc::new(FakeLinks::default()),
        files: Arc::new(FakeFiles),
        player: Arc::new(FakePlayer::default()),
        transcriber: Some(Arc::new(FakeTranscriber)),
    }
}

/// Writes down what it is told. It plays until it is stopped.
#[derive(Default)]
pub struct FakePlayer {
    orders: Mutex<Vec<String>>,
    now: Mutex<Playing>,
}

impl FakePlayer {
    pub fn orders(&self) -> Vec<String> {
        self.orders.lock().unwrap().clone()
    }

    fn order(&self, order: String, now: Playing) {
        self.orders.lock().unwrap().push(order);
        *self.now.lock().unwrap() = now;
    }
}

impl Player for FakePlayer {
    fn play(&self, id: &str, path: &str, from: f32) {
        let now = Playing {
            id: Some(id.into()),
            ..Default::default()
        };
        self.order(format!("{id} {path} {from}"), now);
    }

    fn play_recording(&self, id: &str, recording: Recording) {
        let now = Playing {
            id: Some(id.into()),
            ..Default::default()
        };
        self.order(format!("recording of {} s", recording.seconds()), now);
    }

    fn toggle_pause(&self) {
        let now = self.now();
        let paused = !now.paused;
        self.order("pause or go on".into(), Playing { paused, ..now });
    }

    fn seek(&self, fraction: f32) {
        self.order(format!("go to {fraction}"), self.now());
    }

    fn stop(&self) {
        self.order("stop".into(), Playing::default());
    }

    fn now(&self) -> Playing {
        self.now.lock().unwrap().clone()
    }
}

struct FakeTranscriber;

impl Transcriber for FakeTranscriber {
    fn first_download(&self) -> Option<u64> {
        None
    }

    fn transcribe(
        &self,
        audio: &str,
        _: &dyn Fn(TranscriptionStep),
    ) -> Result<String, TranscriptionError> {
        Ok(format!("said in {audio}"))
    }
}

/// Counts the pages it reads. The "broken" ones have no preview.
#[derive(Default)]
pub struct FakeLinks {
    pub fetched: AtomicUsize,
}

impl LinkPreviews for FakeLinks {
    fn fetch(&self, link: &str) -> Result<LinkCard, PreviewError> {
        self.fetched.fetch_add(1, Ordering::Relaxed);
        if link.contains("broken") {
            return Err(PreviewError("no page".into()));
        }
        let preview = LinkPreview {
            url: link.into(),
            title: "Title".into(),
            ..Default::default()
        };
        Ok(LinkCard {
            preview,
            ..Default::default()
        })
    }
}

/// Nothing is written: the paths only say what would be kept. "old" has an old picture.
struct FakeFiles;

impl MediaFiles for FakeFiles {
    fn prepare(&self, _path: &Path) -> Result<OutgoingFile, FileError> {
        Err(FileError("not used".into()))
    }

    fn encode_voice(&self, _recording: &Recording) -> Result<OutgoingFile, FileError> {
        Err(FileError("not used".into()))
    }

    fn save(&self, id: &str, _media: &Media, _data: &[u8]) -> Result<String, FileError> {
        Ok(format!("/files/{id}"))
    }

    fn save_thumbnail(&self, id: &str, _jpeg: &[u8]) -> Result<String, FileError> {
        Ok(format!("/thumbnails/{id}"))
    }

    fn picture(&self, id: &str) -> SavedPicture {
        match id {
            "old" => SavedPicture::Old("/pictures/old".into()),
            _ => SavedPicture::Unknown,
        }
    }

    fn save_picture(&self, id: &str, jpeg: Option<&[u8]>) -> Result<Option<String>, FileError> {
        Ok(jpeg.map(|_| format!("/pictures/{id}")))
    }

    fn forget_picture(&self, _id: &str) {}
}
