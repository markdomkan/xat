//! Voice notes: microphone recording, Ogg/Opus encoding (what WhatsApp uses for
//! voice notes) and playback. Pure Rust, so it builds the same on macOS and Windows.

use crate::texts::{TextKey, localized, localized_with};
use opus_pure::{
    Application, MAX_PACKET_BYTES, MAX_PACKET_SAMPLES, OggOpusReader, OggOpusWriter, OpusEncoder,
    OpusHead, Trim,
};
use rodio::Source;
use std::num::NonZero;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Instant;

const RATE: u32 = 48_000;

/// Mono samples and their sample rate.
type Take = (Vec<f32>, u32);

pub struct Recorder {
    stop: Arc<AtomicBool>,
    /// Current input level 0..=1000 for the UI meter.
    pub level: Arc<AtomicU32>,
    pub started: Instant,
    handle: Option<std::thread::JoinHandle<anyhow::Result<Take>>>,
}

impl Recorder {
    pub fn start() -> anyhow::Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let level = Arc::new(AtomicU32::new(0));
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();
        let (s, l) = (stop.clone(), level.clone());
        let handle = std::thread::Builder::new()
            .name("mic".into())
            .spawn(move || {
                let mic = rodio::microphone::MicrophoneBuilder::new()
                    .default_device()
                    .and_then(|b| b.default_config())
                    .map_err(|e| anyhow::anyhow!("{e}"))
                    .and_then(|b| {
                        b.prefer_channel_counts([
                            NonZero::new(1).unwrap(),
                            NonZero::new(2).unwrap(),
                        ])
                        .open_stream()
                        .map_err(|e| anyhow::anyhow!("{e}"))
                    });
                let mic = match mic {
                    Ok(m) => {
                        let _ = ready_tx.send(Ok(()));
                        m
                    }
                    Err(e) => {
                        let _ = ready_tx.send(Err(e.to_string()));
                        return Err(e);
                    }
                };
                let channels = mic.channels().get() as usize;
                let rate = mic.sample_rate().get();
                let mut mono = Vec::with_capacity(rate as usize * 60);
                let (mut acc, mut n, mut peak, mut count) = (0.0f32, 0usize, 0.0f32, 0usize);
                for sample in mic {
                    acc += sample;
                    n += 1;
                    if n == channels {
                        let v = acc / channels as f32;
                        mono.push(v);
                        peak = peak.max(v.abs());
                        count += 1;
                        if count >= (rate as usize / 20) {
                            l.store((peak.min(1.0) * 1000.0) as u32, Ordering::Relaxed);
                            peak = 0.0;
                            count = 0;
                            if s.load(Ordering::Relaxed) {
                                break;
                            }
                        }
                        acc = 0.0;
                        n = 0;
                    }
                }
                Ok((mono, rate))
            })?;
        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                stop,
                level,
                started: Instant::now(),
                handle: Some(handle),
            }),
            Ok(Err(e)) => Err(anyhow::anyhow!(localized_with(
                TextKey::MicrophoneUnavailable,
                e.to_string()
            ))),
            Err(_) => Err(anyhow::anyhow!(localized(TextKey::MicrophoneFailed))),
        }
    }

    pub fn elapsed_secs(&self) -> f32 {
        self.started.elapsed().as_secs_f32()
    }

    /// Stop recording and return mono samples plus their sample rate.
    pub fn finish(mut self) -> anyhow::Result<(Vec<f32>, u32)> {
        self.stop.store(true, Ordering::Relaxed);
        self.handle
            .take()
            .unwrap()
            .join()
            .map_err(|_| anyhow::anyhow!("mic thread panicked"))?
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Linear resampling; plenty for speech.
pub fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || input.is_empty() {
        return input.to_vec();
    }
    let ratio = from as f64 / to as f64;
    let out_len = (input.len() as f64 / ratio) as usize;
    (0..out_len)
        .map(|i| {
            let pos = i as f64 * ratio;
            let idx = pos as usize;
            let frac = (pos - idx as f64) as f32;
            let a = input[idx];
            let b = *input.get(idx + 1).unwrap_or(&a);
            a + (b - a) * frac
        })
        .collect()
}

/// Encode mono samples as an Ogg/Opus voice note.
/// Returns (file bytes, duration in seconds, 64-byte WhatsApp waveform).
pub fn encode_voice(samples: &[f32], rate: u32) -> anyhow::Result<(Vec<u8>, u32, Vec<u8>)> {
    let mut pcm = resample(samples, rate, RATE);
    let frame = (RATE / 50) as usize; // 20 ms
    let seconds = (pcm.len() as f32 / RATE as f32).round().max(1.0) as u32;
    let waveform = waveform(&pcm);

    let mut encoder = OpusEncoder::new(RATE as i32, 1, Application::Voip)?;
    encoder.bitrate_bps = 32_000;
    let head = OpusHead::for_encoder(&encoder, RATE);
    // Pad to whole frames (plus the encoder's look-ahead so the tail is not cut).
    let pad = frame - pcm.len() % frame + frame;
    pcm.extend(std::iter::repeat_n(0.0, pad));

    let mut out = Vec::new();
    let mut writer = OggOpusWriter::new(&mut out, head)?;
    let mut packet = vec![0u8; MAX_PACKET_BYTES];
    for block in pcm.chunks_exact(frame) {
        let n = encoder.encode(block, frame, &mut packet)?;
        writer.write_packet(&packet[..n])?;
    }
    writer.finish()?;
    Ok((out, seconds, waveform))
}

/// WhatsApp's waveform: 64 amplitude buckets in 0..=100.
fn waveform(pcm: &[f32]) -> Vec<u8> {
    let buckets = 64;
    let chunk = (pcm.len() / buckets).max(1);
    let levels: Vec<f32> = (0..buckets)
        .map(|i| {
            let s = &pcm[(i * chunk).min(pcm.len())..((i + 1) * chunk).min(pcm.len())];
            if s.is_empty() {
                0.0
            } else {
                (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt()
            }
        })
        .collect();
    let max = levels.iter().cloned().fold(0.0001f32, f32::max);
    levels.iter().map(|l| ((l / max) * 100.0) as u8).collect()
}

/// 64-bucket waveform computed from an audio file on disk (for audio sent without one).
pub fn file_waveform(path: &str) -> Option<Vec<u8>> {
    let bytes = std::fs::read(path).ok()?;
    let samples: Vec<f32> = if bytes.starts_with(b"OggS") {
        decode_ogg_opus(&bytes, RATE).ok()?.0
    } else {
        let dec = rodio::Decoder::new(std::io::Cursor::new(bytes)).ok()?;
        dec.take(48_000 * 2 * 60 * 20).collect()
    };
    (!samples.is_empty()).then(|| waveform(&samples))
}

/// The samples of an audio file as a single channel, at `rate`.
pub fn mono_samples(path: &str, rate: u32) -> anyhow::Result<Vec<f32>> {
    let bytes = std::fs::read(path)?;
    let (samples, channels, from) = if bytes.starts_with(b"OggS") {
        let (samples, channels) = decode_ogg_opus(&bytes, rate)?;
        (samples, channels, rate)
    } else {
        let sound = rodio::Decoder::new(std::io::Cursor::new(bytes))?;
        let (channels, from) = (sound.channels().get(), sound.sample_rate().get());
        (sound.collect(), channels, from)
    };
    let mono: Vec<f32> = samples
        .chunks(channels as usize)
        .map(|all| all.iter().sum::<f32>() / all.len() as f32)
        .collect();
    Ok(resample(&mono, from, rate))
}

fn decode_ogg_opus(bytes: &[u8], rate: u32) -> anyhow::Result<(Vec<f32>, u16)> {
    let mut reader = OggOpusReader::new(std::io::Cursor::new(bytes))?;
    let head = reader.head().clone();
    let channels = head.channel_count as usize;
    let mut decoder = head.decoder(rate as i32)?;
    let mut trim = Trim::new(&head, rate as i32, channels)?;
    let mut block = vec![0.0f32; MAX_PACKET_SAMPLES * channels];
    let mut samples = Vec::new();
    for packet in reader.packets() {
        let packet = packet?;
        let n = decoder.decode(&packet.data, MAX_PACKET_SAMPLES, &mut block)?;
        samples.extend_from_slice(trim.keep(&packet, &block[..n * channels]));
    }
    Ok((samples, channels as u16))
}

/// Plays one audio message at a time.
pub struct Player {
    sink: Option<rodio::MixerDeviceSink>,
    player: Option<rodio::Player>,
    pub playing: Option<String>,
    pub duration: f32,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            sink: None,
            player: None,
            playing: None,
            duration: 0.0,
        }
    }
}

impl Player {
    pub fn play(&mut self, msg_id: &str, path: &str) -> anyhow::Result<()> {
        self.stop();
        if self.sink.is_none() {
            let mut sink = rodio::DeviceSinkBuilder::open_default_sink()
                .map_err(|e| anyhow::anyhow!("{e}"))?;
            sink.log_on_drop(false);
            self.sink = Some(sink);
        }
        let player = rodio::Player::connect_new(self.sink.as_ref().unwrap().mixer());
        let bytes = std::fs::read(path)?;
        if bytes.starts_with(b"OggS") {
            let (samples, channels) = decode_ogg_opus(&bytes, RATE)?;
            self.duration = samples.len() as f32 / channels as f32 / RATE as f32;
            player.append(rodio::buffer::SamplesBuffer::new(
                NonZero::new(channels).unwrap(),
                NonZero::new(RATE).unwrap(),
                samples,
            ));
        } else {
            let dec = rodio::Decoder::new(std::io::Cursor::new(bytes))
                .map_err(|e| anyhow::anyhow!("{e}"))?;
            self.duration = dec.total_duration().map(|d| d.as_secs_f32()).unwrap_or(0.0);
            player.append(dec);
        }
        player.play();
        self.player = Some(player);
        self.playing = Some(msg_id.to_string());
        Ok(())
    }

    /// Play raw mono samples (used to preview a recording before sending).
    pub fn play_samples(&mut self, id: &str, samples: &[f32], rate: u32) -> anyhow::Result<()> {
        self.stop();
        if self.sink.is_none() {
            let mut sink = rodio::DeviceSinkBuilder::open_default_sink()
                .map_err(|e| anyhow::anyhow!("{e}"))?;
            sink.log_on_drop(false);
            self.sink = Some(sink);
        }
        let player = rodio::Player::connect_new(self.sink.as_ref().unwrap().mixer());
        self.duration = samples.len() as f32 / rate as f32;
        player.append(rodio::buffer::SamplesBuffer::new(
            NonZero::new(1).unwrap(),
            NonZero::new(rate.max(1)).unwrap(),
            samples.to_vec(),
        ));
        player.play();
        self.player = Some(player);
        self.playing = Some(id.to_string());
        Ok(())
    }

    pub fn stop(&mut self) {
        if let Some(p) = self.player.take() {
            p.stop();
        }
        self.playing = None;
    }

    pub fn toggle_pause(&mut self) {
        if let Some(p) = &self.player {
            if p.is_paused() { p.play() } else { p.pause() }
        }
    }

    pub fn is_paused(&self) -> bool {
        self.player.as_ref().is_some_and(|p| p.is_paused())
    }

    /// Playback progress 0..=1 of the current message; clears state when finished.
    pub fn progress(&mut self) -> f32 {
        let Some(p) = &self.player else { return 0.0 };
        if p.empty() {
            self.stop();
            return 0.0;
        }
        if self.duration <= 0.0 {
            0.0
        } else {
            (p.get_pos().as_secs_f32() / self.duration).clamp(0.0, 1.0)
        }
    }

    /// Jump to a fraction (0..=1) of the current message.
    pub fn seek(&mut self, fraction: f32) {
        if let Some(p) = &self.player {
            let secs = (fraction.clamp(0.0, 1.0) * self.duration).max(0.0);
            if let Err(e) = p.try_seek(std::time::Duration::from_secs_f32(secs)) {
                log::warn!("seek failed: {e}");
            }
        }
    }

    pub fn position(&self) -> f32 {
        self.player
            .as_ref()
            .map(|p| p.get_pos().as_secs_f32())
            .unwrap_or(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voice_note_roundtrip() {
        // 2 s of a 440 Hz tone at 44.1 kHz (a typical mic rate) to exercise resampling.
        let rate = 44_100;
        let samples: Vec<f32> = (0..rate * 2)
            .map(|i| (i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 0.5)
            .collect();
        let (ogg, seconds, waveform) = encode_voice(&samples, rate).unwrap();
        assert!(ogg.starts_with(b"OggS"));
        assert_eq!(seconds, 2);
        assert_eq!(waveform.len(), 64);
        let (decoded, channels) = decode_ogg_opus(&ogg, RATE).unwrap();
        assert_eq!(channels, 1);
        let secs = decoded.len() as f32 / RATE as f32;
        assert!((secs - 2.0).abs() < 0.1, "decoded {secs}s");
        let rms = (decoded.iter().map(|v| v * v).sum::<f32>() / decoded.len() as f32).sqrt();
        assert!(rms > 0.2, "audio survived encoding (rms {rms})");

        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("voice.ogg");
        std::fs::write(&file, &ogg).unwrap();
        let mono = mono_samples(file.to_str().unwrap(), 16_000).unwrap();
        assert!((mono.len() as f32 / 16_000.0 - 2.0).abs() < 0.1);
    }
}
