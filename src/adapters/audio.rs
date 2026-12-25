//! Sound, in pure Rust so it builds the same on macOS and Windows: the microphone, voice notes
//! (Ogg/Opus), the files that arrive and the speakers.

mod decoding;
mod encoding;
mod microphone;
mod player;
mod speakers;

pub use decoding::FileWaveforms;
#[cfg(not(all(windows, target_arch = "aarch64")))]
pub use decoding::mono_samples;
pub use encoding::encode_voice;
pub use microphone::DefaultMicrophone;
pub use player::AudioPlayer;

/// The one that Opus works best with.
const RATE: u32 = 48_000;
/// How many levels a waveform has.
const LEVELS: usize = 64;

/// How loud each part of a sound is, from 0 to 100.
fn waveform(samples: &[f32]) -> Vec<u8> {
    let part = (samples.len() / LEVELS).max(1);
    let mut parts = samples.chunks(part);
    let levels: Vec<f32> = (0..LEVELS)
        .map(|_| parts.next().map_or(0.0, loudness))
        .collect();
    let max = levels.iter().copied().fold(0.0001, f32::max);
    levels.iter().map(|l| (l / max * 100.0) as u8).collect()
}

fn loudness(samples: &[f32]) -> f32 {
    (samples.iter().map(|v| v * v).sum::<f32>() / samples.len() as f32).sqrt()
}

#[cfg(test)]
#[path = "../../tests/unit/adapters/audio.rs"]
mod tests;
