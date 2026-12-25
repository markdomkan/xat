//! Recording. The sound of the microphone can't move between threads, so each take has its own.

use crate::application::ports::{Microphone, RecordingError, Take};
use crate::domain::Recording;
use crate::texts::{TextKey, localized, localized_with};
use rodio::Source;
use rodio::microphone::{self, MicrophoneBuilder};
use std::num::NonZero;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;
use std::time::Instant;

/// How many times per second the level changes, and the order to stop is looked at.
const UPDATES: u32 = 20;
/// `Meter::level` is a whole number up to this.
const FULL_LEVEL: f32 = 1000.0;

/// The one that the system uses by default.
pub struct DefaultMicrophone;

struct MicrophoneTake {
    meter: Arc<Meter>,
    started: Instant,
    /// Only missing once it has finished.
    thread: Option<JoinHandle<Option<Recording>>>,
}

/// What a take and its thread tell each other.
#[derive(Default)]
struct Meter {
    level: AtomicU32,
    stopped: AtomicBool,
}

impl Microphone for DefaultMicrophone {
    fn record(&self) -> Result<Box<dyn Take>, RecordingError> {
        let meter = Arc::new(Meter::default());
        let (ready, opened) = mpsc::channel();
        let shared = meter.clone();
        let thread = std::thread::Builder::new()
            .name("mic".into())
            .spawn(move || record(&shared, &ready))
            .map_err(|_| RecordingError(localized(TextKey::MicrophoneFailed)))?;
        match opened.recv() {
            Ok(Ok(())) => Ok(Box::new(MicrophoneTake {
                meter,
                started: Instant::now(),
                thread: Some(thread),
            })),
            Ok(Err(e)) => Err(RecordingError(localized_with(
                TextKey::MicrophoneUnavailable,
                e.to_string(),
            ))),
            Err(_) => Err(RecordingError(localized(TextKey::MicrophoneFailed))),
        }
    }
}

impl Take for MicrophoneTake {
    fn seconds(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    fn level(&self) -> f32 {
        let level = self.meter.level.load(Ordering::Relaxed) as f32 / FULL_LEVEL;
        // Closer to how people hear it.
        level.sqrt()
    }

    fn finish(mut self: Box<Self>) -> Result<Recording, RecordingError> {
        self.meter.stopped.store(true, Ordering::Relaxed);
        let recording = self.thread.take().and_then(|thread| thread.join().ok());
        let recording = recording.flatten();
        recording.ok_or_else(|| RecordingError(localized(TextKey::MicrophoneFailed)))
    }
}

impl Drop for MicrophoneTake {
    fn drop(&mut self) {
        self.meter.stopped.store(true, Ordering::Relaxed);
    }
}

/// Records until the meter says to stop, after telling through `ready` whether it could start.
fn record(meter: &Meter, ready: &mpsc::Sender<Result<(), String>>) -> Option<Recording> {
    match open() {
        Ok(microphone) => {
            let _ = ready.send(Ok(()));
            Some(listen(microphone, meter))
        }
        Err(e) => {
            let _ = ready.send(Err(e.to_string()));
            None
        }
    }
}

fn open() -> anyhow::Result<microphone::Microphone> {
    let one_or_two = [NonZero::<u16>::MIN, NonZero::<u16>::MIN.saturating_add(1)];
    let microphone = MicrophoneBuilder::new()
        .default_device()?
        .default_config()?
        .prefer_channel_counts(one_or_two)
        .open_stream()?;
    Ok(microphone)
}

fn listen(mut microphone: microphone::Microphone, meter: &Meter) -> Recording {
    let channels = usize::from(microphone.channels().get());
    let rate = microphone.sample_rate().get();
    let update = (rate / UPDATES) as usize * channels;
    let mut samples = Vec::new();
    while !meter.stopped.load(Ordering::Relaxed) {
        let heard: Vec<f32> = microphone.by_ref().take(update).collect();
        if heard.is_empty() {
            break;
        }
        let mix = |all: &[f32]| all.iter().sum::<f32>() / channels as f32;
        let start = samples.len();
        samples.extend(heard.chunks_exact(channels).map(mix));
        let peak = samples[start..]
            .iter()
            .fold(0.0_f32, |max, v| max.max(v.abs()));
        let level = (peak.min(1.0) * FULL_LEVEL) as u32;
        meter.level.store(level, Ordering::Relaxed);
    }
    Recording { samples, rate }
}
