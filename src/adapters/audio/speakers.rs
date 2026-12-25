//! What sounds now. It stays in one thread, the one of `player`.

use super::RATE;
use super::decoding::{decode_opus, is_opus};
use crate::application::ports::Playing;
use crate::domain::Recording;
use anyhow::Context;
use rodio::Source;
use rodio::buffer::SamplesBuffer;
use rodio::{DeviceSinkBuilder, MixerDeviceSink};
use std::io::Cursor;
use std::num::NonZero;
use std::time::Duration;

/// Plays one sound at a time.
#[derive(Default)]
pub struct Speakers {
    /// Opened the first time that something sounds.
    device: Option<MixerDeviceSink>,
    current: Option<Current>,
}

struct Current {
    id: String,
    output: rodio::Player,
    /// Seconds.
    duration: f32,
}

impl Speakers {
    pub fn play_file(&mut self, id: String, path: &str) -> anyhow::Result<()> {
        self.stop();
        let file = std::fs::read(path)?;
        if is_opus(&file) {
            let sound = decode_opus(&file, RATE)?;
            return self.play(id, buffer(sound.channels, sound.rate, sound.samples)?);
        }
        self.play(id, rodio::Decoder::new(Cursor::new(file))?)
    }

    pub fn play_recording(&mut self, id: String, recording: Recording) -> anyhow::Result<()> {
        self.stop();
        self.play(id, buffer(1, recording.rate, recording.samples)?)
    }

    fn play(&mut self, id: String, sound: impl Source + Send + 'static) -> anyhow::Result<()> {
        let device = match self.device.take() {
            Some(device) => device,
            None => open()?,
        };
        let output = rodio::Player::connect_new(self.device.insert(device).mixer());
        let duration = sound.total_duration().map_or(0.0, |d| d.as_secs_f32());
        output.append(sound);
        output.play();
        self.current = Some(Current {
            id,
            output,
            duration,
        });
        Ok(())
    }

    pub fn stop(&mut self) {
        if let Some(current) = self.current.take() {
            current.output.stop();
        }
    }

    pub fn toggle_pause(&self) {
        let Some(Current { output, .. }) = &self.current else {
            return;
        };
        if output.is_paused() {
            output.play();
        } else {
            output.pause();
        }
    }

    /// Jump to a fraction (0..=1) of the sound.
    pub fn seek(&self, fraction: f32) {
        let Some(current) = &self.current else {
            return;
        };
        let position = Duration::from_secs_f32(fraction.clamp(0.0, 1.0) * current.duration);
        if let Err(e) = current.output.try_seek(position) {
            log::warn!("seek failed: {e}");
        }
    }

    /// Forget the sound if it has ended.
    pub fn check_end(&mut self) {
        if self.current.as_ref().is_some_and(|c| c.output.empty()) {
            self.stop();
        }
    }

    pub fn now(&self) -> Playing {
        let playing = |current: &Current| Playing {
            id: Some(current.id.clone()),
            paused: current.output.is_paused(),
            position: current.output.get_pos().as_secs_f32(),
            duration: current.duration,
        };
        self.current.as_ref().map(playing).unwrap_or_default()
    }
}

fn open() -> anyhow::Result<MixerDeviceSink> {
    let mut device = DeviceSinkBuilder::open_default_sink()?;
    device.log_on_drop(false);
    Ok(device)
}

fn buffer(channels: u16, rate: u32, samples: Vec<f32>) -> anyhow::Result<SamplesBuffer> {
    let channels = NonZero::new(channels).context("a sound without channels")?;
    let rate = NonZero::new(rate).context("a sound without a rate")?;
    Ok(SamplesBuffer::new(channels, rate, samples))
}
