//! Speech to text with Whisper, on this computer. Its model is downloaded the first time.

mod model;

use self::model::Model;
use super::audio;
use super::storage::data_dir;
use crate::application::ports::{Transcriber, TranscriptionError, TranscriptionStep};
use std::num::NonZero;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

/// What Whisper listens to.
const RATE: u32 = 16_000;
/// It refuses audios shorter than this many samples, so silence is added to them.
const SHORTEST: usize = RATE as usize * 11 / 10;

/// The best one for Catalan, Spanish and English in the measures of #116.
const TURBO: Model = Model {
    name: "ggml-large-v3-turbo-q5_0.bin",
    url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin",
    bytes: 574_041_195,
    sha256: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
};

pub struct Whisper {
    folder: PathBuf,
    /// One audio at a time: each one takes all the memory and processor it can.
    busy: Mutex<()>,
}

/// `None` if this computer is too old for it.
pub fn transcriber() -> Option<Arc<dyn Transcriber>> {
    if !can_run() {
        return None;
    }
    whisper_rs::install_logging_hooks();
    Some(Arc::new(Whisper {
        // Not of an account: logging out leaves it here.
        folder: data_dir().join("models"),
        busy: Mutex::default(),
    }))
}

/// The instructions that whisper.cpp is built with. Processors have had them since about 2013.
#[cfg(target_arch = "x86_64")]
fn can_run() -> bool {
    is_x86_feature_detected!("avx2")
        && is_x86_feature_detected!("bmi2")
        && is_x86_feature_detected!("fma")
        && is_x86_feature_detected!("f16c")
}

#[cfg(not(target_arch = "x86_64"))]
fn can_run() -> bool {
    true
}

impl Transcriber for Whisper {
    fn first_download(&self) -> Option<u64> {
        (!TURBO.is_in(&self.folder)).then_some(TURBO.bytes)
    }

    fn transcribe(
        &self,
        audio: &str,
        progress: &dyn Fn(TranscriptionStep),
    ) -> Result<String, TranscriptionError> {
        let _turn = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        self.try_transcribe(audio, progress)
            .map_err(|e| TranscriptionError(e.to_string()))
    }
}

impl Whisper {
    fn try_transcribe(
        &self,
        audio: &str,
        progress: &dyn Fn(TranscriptionStep),
    ) -> anyhow::Result<String> {
        self.get_ready(progress)?;
        let mut samples = audio::mono_samples(audio, RATE)?;
        samples.resize(samples.len().max(SHORTEST), 0.0);
        let model = self.folder.join(TURBO.name);
        write_down(&model, &samples, true).or_else(|e| {
            log::warn!("the graphics card could not do it: {e}");
            write_down(&model, &samples, false)
        })
    }

    /// Download the model if it is not here yet.
    fn get_ready(&self, progress: &dyn Fn(TranscriptionStep)) -> anyhow::Result<()> {
        if TURBO.is_in(&self.folder) {
            return Ok(());
        }
        TURBO.download(&self.folder, |percent| {
            progress(TranscriptionStep::Downloading { percent });
        })?;
        progress(TranscriptionStep::Writing);
        Ok(())
    }
}

/// The model is only in memory while it is used: it takes about 1 GB. Without a graphics card that
/// serves, `graphics` changes nothing.
fn write_down(model: &Path, samples: &[f32], graphics: bool) -> anyhow::Result<String> {
    let mut options = WhisperContextParameters::default();
    options.use_gpu(graphics).flash_attn(true);
    let whisper = WhisperContext::new_with_params(model, options)?;
    let mut params = FullParams::new(SamplingStrategy::BeamSearch {
        beam_size: 5,
        patience: -1.0,
    });
    params.set_language(Some("auto"));
    params.set_n_threads(threads());
    params.set_print_progress(false);
    params.set_print_realtime(false);
    // The timestamps are not shown, but without them it skips sentences.
    params.set_print_timestamps(false);
    let mut state = whisper.create_state()?;
    state.full(params, samples)?;
    let text: String = state.as_iter().map(|part| part.to_string()).collect();
    Ok(text.trim().to_string())
}

/// Half of what the processor offers: the other half is of slower or shared cores.
fn threads() -> i32 {
    let all = std::thread::available_parallelism().map_or(4, NonZero::get);
    (all / 2).clamp(1, 8) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `XAT_WHISPER_AUDIO=voice.ogg cargo test -- --ignored --nocapture writes_down`
    #[test]
    #[ignore = "downloads the model and needs an audio"]
    fn writes_down_an_audio() {
        let audio = std::env::var("XAT_WHISPER_AUDIO").unwrap();
        let start = std::time::Instant::now();
        let text = transcriber().unwrap().transcribe(&audio, &|_| {}).unwrap();
        println!("{:.1} s: {text}", start.elapsed().as_secs_f32());
        assert!(!text.is_empty());
    }
}
