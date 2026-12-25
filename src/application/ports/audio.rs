use crate::domain::Recording;

/// Plays audio messages and voice notes, one at a time.
pub trait Player: Send + Sync {
    /// Start a file at a fraction (0..=1) of its length. Returns at once. `id` is what
    /// `now` says while it plays.
    fn play(&self, id: &str, path: &str, from: f32);
    /// The same for a recording that is not in a file.
    fn play_recording(&self, id: &str, recording: Recording);
    fn toggle_pause(&self);
    /// Go to a fraction (0..=1) of the length of what is playing.
    fn seek(&self, fraction: f32);
    fn stop(&self);
    fn now(&self) -> Playing;
}

/// What is being played.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Playing {
    pub id: Option<String>,
    pub paused: bool,
    /// Seconds.
    pub position: f32,
    pub duration: f32,
}

/// Records with the microphone.
pub trait Microphone: Send + Sync {
    fn record(&self) -> Result<Box<dyn Take>, RecordingError>;
}

/// A recording in progress.
pub trait Take: Send {
    fn seconds(&self) -> f64;
    /// How loud it is now, from 0 to 1.
    fn level(&self) -> f32;
    fn finish(self: Box<Self>) -> Result<Recording, RecordingError>;
}

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct RecordingError(pub String);

/// Works out how loud an audio file is along its length, in levels from 0 to 100.
pub trait Waveforms: Send + Sync {
    fn of_file(&self, path: &str) -> Option<Vec<u8>>;
}

/// Writes down what is said in an audio, on this computer.
pub trait Transcriber: Send + Sync {
    /// How many bytes it has to download before the first time.
    fn first_download(&self) -> Option<u64>;

    /// The text of the file, empty if nobody speaks. It takes a while, and tells `progress` when
    /// its step changes; it starts as `Writing`.
    fn transcribe(
        &self,
        audio: &str,
        progress: &dyn Fn(TranscriptionStep),
    ) -> Result<String, TranscriptionError>;
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TranscriptionStep {
    /// What it needs the first time.
    Downloading {
        percent: u8,
    },
    Writing,
}

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct TranscriptionError(pub String);
