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
mod tests {
    use super::decoding::{Sound, decode_opus, is_opus};
    use super::*;
    use crate::domain::Recording;

    #[test]
    fn voice_note_roundtrip() {
        // 2 s of a 440 Hz tone at 44.1 kHz (a typical mic rate) to exercise resampling.
        let rate = 44_100;
        let samples: Vec<f32> = (0..rate * 2)
            .map(|i| (i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 0.5)
            .collect();
        let voice = encode_voice(&Recording { samples, rate }).unwrap();
        assert!(is_opus(&voice.file));
        assert_eq!(voice.seconds, 2);
        assert_eq!(voice.waveform.len(), 64);
        let decoded = decode_opus(&voice.file, RATE).unwrap();
        let Sound {
            channels, samples, ..
        } = decoded;
        assert_eq!(channels, 1);
        let secs = samples.len() as f32 / RATE as f32;
        assert!((secs - 2.0).abs() < 0.1, "decoded {secs}s");
        let rms = (samples.iter().map(|v| v * v).sum::<f32>() / samples.len() as f32).sqrt();
        assert!(rms > 0.2, "audio survived encoding (rms {rms})");

        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("voice.ogg");
        std::fs::write(&file, &voice.file).unwrap();
        let mono = mono_samples(file.to_str().unwrap(), 16_000).unwrap();
        assert!((mono.len() as f32 / 16_000.0 - 2.0).abs() < 0.1);
    }
}
