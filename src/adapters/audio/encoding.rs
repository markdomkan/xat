//! Voice notes as files.

use super::{RATE, waveform};
use crate::domain::Recording;
use opus_pure::{Application, MAX_PACKET_BYTES, OggOpusWriter, OpusEncoder, OpusHead};

/// 20 ms.
const FRAME: usize = RATE as usize / 50;
const BITS_PER_SECOND: i32 = 32_000;

pub struct EncodedVoice {
    /// Ogg/Opus.
    pub file: Vec<u8>,
    pub seconds: u32,
    pub waveform: Vec<u8>,
}

pub fn encode_voice(recording: &Recording) -> anyhow::Result<EncodedVoice> {
    let recording = recording.clone().at_rate(RATE);
    let seconds = recording.seconds().round().max(1.0) as u32;
    let waveform = waveform(&recording.samples);
    Ok(EncodedVoice {
        file: write(recording.samples)?,
        seconds,
        waveform,
    })
}

fn write(mut samples: Vec<f32>) -> anyhow::Result<Vec<u8>> {
    let mut encoder = OpusEncoder::new(RATE as i32, 1, Application::Voip)?;
    encoder.bitrate_bps = BITS_PER_SECOND;
    let head = OpusHead::for_encoder(&encoder, RATE);
    // Whole frames, plus one for what the encoder looks ahead, so the end is not cut.
    let padding = FRAME - samples.len() % FRAME + FRAME;
    samples.extend(std::iter::repeat_n(0.0, padding));

    let mut file = Vec::new();
    let mut writer = OggOpusWriter::new(&mut file, head)?;
    let mut packet = vec![0; MAX_PACKET_BYTES];
    for frame in samples.as_chunks::<FRAME>().0 {
        let length = encoder.encode(frame, FRAME, &mut packet)?;
        writer.write_packet(&packet[..length])?;
    }
    writer.finish()?;
    Ok(file)
}
