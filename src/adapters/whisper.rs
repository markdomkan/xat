//! Speech to text with Whisper, on this computer. Its model is downloaded the first time.

use super::audio;
use super::storage::data_dir;
use crate::application::ports::{Transcriber, TranscriptionError, TranscriptionStep};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

/// What Whisper listens to.
const RATE: u32 = 16_000;
/// It refuses audios shorter than this many samples, so silence is added to them.
const SHORTEST: usize = RATE as usize * 11 / 10;

struct Model {
    name: &'static str,
    url: &'static str,
    bytes: u64,
    sha256: &'static str,
}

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
    whisper_rs::install_logging_hooks();
    let whisper = Whisper {
        // Not of an account: logging out leaves it here.
        folder: data_dir().join("models"),
        busy: Mutex::default(),
    };
    can_run().then(|| Arc::new(whisper) as Arc<dyn Transcriber>)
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
        let _turn = self.busy.lock().unwrap_or_else(|e| e.into_inner());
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
        if !TURBO.is_in(&self.folder) {
            TURBO.download(&self.folder, |percent| {
                progress(TranscriptionStep::Downloading { percent })
            })?;
            progress(TranscriptionStep::Writing);
        }
        let mut samples = audio::mono_samples(audio, RATE)?;
        samples.resize(samples.len().max(SHORTEST), 0.0);
        write_down(&self.folder.join(TURBO.name), &samples)
    }
}

/// The model is only in memory while it is used: it takes about 1 GB.
fn write_down(model: &Path, samples: &[f32]) -> anyhow::Result<String> {
    let mut options = WhisperContextParameters::default();
    options.flash_attn(true);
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
    let all = std::thread::available_parallelism().map_or(4, |n| n.get());
    (all / 2).clamp(1, 8) as i32
}

impl Model {
    /// It only gets its name once it is complete and checked.
    fn is_in(&self, folder: &Path) -> bool {
        folder.join(self.name).exists()
    }

    fn download(&self, folder: &Path, progress: impl Fn(u8)) -> anyhow::Result<()> {
        std::fs::create_dir_all(folder)?;
        let part = folder.join(format!("{}.part", self.name));
        let done = self
            .fetch(&part, progress)
            .and_then(|()| Ok(std::fs::rename(&part, folder.join(self.name))?));
        if done.is_err() {
            let _ = std::fs::remove_file(&part);
        }
        done
    }

    fn fetch(&self, part: &Path, progress: impl Fn(u8)) -> anyhow::Result<()> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            .timeout_recv_body(Some(Duration::from_secs(2 * 3600)))
            .build()
            .into();
        let body = agent.get(self.url).call()?.into_body();
        let mut body = body.into_reader().take(self.bytes);
        let mut file = std::fs::File::create(part)?;
        let mut hash = Sha256::new();
        let (mut chunk, mut read, mut shown) = (vec![0; 64 * 1024], 0, None);
        loop {
            let n = body.read(&mut chunk)?;
            if n == 0 {
                break;
            }
            file.write_all(&chunk[..n])?;
            hash.update(&chunk[..n]);
            read += n as u64;
            let percent = (read * 100 / self.bytes) as u8;
            if shown.replace(percent) != Some(percent) {
                progress(percent);
            }
        }
        file.sync_all()?;
        let hash: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
        anyhow::ensure!(hash == self.sha256, "the model did not arrive complete");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    /// A model that a server of this computer gives once.
    fn model(sha256: &'static str) -> Model {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", server.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut client, _) = server.accept().unwrap();
            let _ = client.read(&mut [0; 1024]);
            let _ = client.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello");
        });
        Model {
            name: "model.bin",
            url: url.leak(),
            bytes: 5,
            sha256,
        }
    }

    #[test]
    fn a_model_is_kept_once_it_is_complete() {
        let folder = tempfile::tempdir().unwrap();
        let model = model("2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824");
        let shown = Mutex::new(vec![]);
        let progress = |percent| shown.lock().unwrap().push(percent);
        model.download(folder.path(), progress).unwrap();
        assert!(model.is_in(folder.path()));
        assert_eq!(shown.lock().unwrap().last(), Some(&100));
    }

    #[test]
    fn a_damaged_model_is_not_kept() {
        let folder = tempfile::tempdir().unwrap();
        let model = model("another");
        assert!(model.download(folder.path(), |_| {}).is_err());
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
    }

    /// `XAT_WHISPER_AUDIO=voice.ogg cargo test --release -- --ignored --nocapture writes_down`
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
