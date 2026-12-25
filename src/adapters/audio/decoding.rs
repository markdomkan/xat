//! Reading audio files.

use super::{RATE, waveform};
use crate::application::ports::Waveforms;
use crate::domain::Recording;
use opus_pure::{MAX_PACKET_SAMPLES, OggOpusReader, Trim};
use rodio::Source;
use std::io::Cursor;

/// The samples of a sound, interleaved by channel.
pub struct Sound {
    pub samples: Vec<f32>,
    pub channels: u16,
    /// Samples per second in each channel.
    pub rate: u32,
}

impl Sound {
    /// `rate` is only a wish: other formats than Opus come with their own.
    fn read(path: &str, rate: u32) -> anyhow::Result<Self> {
        let bytes = std::fs::read(path)?;
        if is_opus(&bytes) {
            return decode_opus(&bytes, rate);
        }
        let sound = rodio::Decoder::new(Cursor::new(bytes))?;
        Ok(Self {
            channels: sound.channels().get(),
            rate: sound.sample_rate().get(),
            samples: sound.collect(),
        })
    }

    fn into_mono(self) -> Recording {
        let mix = |all: &[f32]| all.iter().sum::<f32>() / all.len() as f32;
        let samples = self.samples.chunks(usize::from(self.channels)).map(mix);
        Recording {
            samples: samples.collect(),
            rate: self.rate,
        }
    }
}

pub fn is_opus(file: &[u8]) -> bool {
    file.starts_with(b"OggS")
}

pub fn decode_opus(file: &[u8], rate: u32) -> anyhow::Result<Sound> {
    let mut reader = OggOpusReader::new(Cursor::new(file))?;
    let head = reader.head().clone();
    let channels = usize::from(head.channel_count);
    let mut decoder = head.decoder(rate as i32)?;
    let mut trim = Trim::new(&head, rate as i32, channels)?;
    let mut block = vec![0.0; MAX_PACKET_SAMPLES * channels];
    let mut samples = Vec::new();
    for packet in reader.packets() {
        let packet = packet?;
        let length = decoder.decode(&packet.data, MAX_PACKET_SAMPLES, &mut block)?;
        samples.extend_from_slice(trim.keep(&packet, &block[..length * channels]));
    }
    Ok(Sound {
        samples,
        channels: channels as u16,
        rate,
    })
}

/// The samples of an audio file as a single channel, at `rate`.
#[cfg(not(all(windows, target_arch = "aarch64")))]
pub fn mono_samples(path: &str, rate: u32) -> anyhow::Result<Vec<f32>> {
    Ok(Sound::read(path, rate)?.into_mono().at_rate(rate).samples)
}

/// Listens to the file, for the audios that come without a waveform.
pub struct FileWaveforms;

impl Waveforms for FileWaveforms {
    fn of_file(&self, path: &str) -> Option<Vec<u8>> {
        let sound = Sound::read(path, RATE).ok()?.into_mono();
        (!sound.samples.is_empty()).then(|| waveform(&sound.samples))
    }
}
