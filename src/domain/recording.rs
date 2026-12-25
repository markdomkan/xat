//! Sound in one channel, as it comes from the microphone.

#[derive(Debug, Clone, PartialEq)]
pub struct Recording {
    pub samples: Vec<f32>,
    /// Samples per second.
    pub rate: u32,
}

impl Recording {
    pub fn seconds(&self) -> f64 {
        self.samples.len() as f64 / f64::from(self.rate)
    }

    /// Put `next` after this one, whatever its rate.
    pub fn append(&mut self, next: Self) {
        self.samples.extend(next.at_rate(self.rate).samples);
    }

    /// The same sound with another rate. Linear, which is plenty for speech.
    pub fn at_rate(self, rate: u32) -> Self {
        if self.rate == rate || self.samples.is_empty() {
            return Self { rate, ..self };
        }
        let step = f64::from(self.rate) / f64::from(rate);
        let length = (self.samples.len() as f64 / step) as usize;
        let samples = (0..length)
            .map(|i| self.level_at(i as f64 * step))
            .collect();
        Self { samples, rate }
    }

    /// Between two samples, what a line from one to the other says.
    fn level_at(&self, position: f64) -> f32 {
        let index = position as usize;
        let from = self.samples[index];
        let to = self.samples.get(index + 1).copied().unwrap_or(from);
        from + (to - from) * (position - index as f64) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recording(samples: &[f32], rate: u32) -> Recording {
        Recording {
            samples: samples.to_vec(),
            rate,
        }
    }

    #[test]
    fn another_rate_keeps_the_length() {
        let up = recording(&[0.0, 1.0, 0.0, 1.0], 4).at_rate(8);
        assert_eq!(up.samples, [0.0, 0.5, 1.0, 0.5, 0.0, 0.5, 1.0, 1.0]);
        assert_eq!((up.rate, up.seconds()), (8, 1.0));
        assert_eq!(up.at_rate(4), recording(&[0.0, 1.0, 0.0, 1.0], 4));
    }

    #[test]
    fn a_recording_goes_on_with_another_microphone() {
        let mut note = recording(&[0.5; 4], 4);
        note.append(recording(&[0.5; 16], 8));
        assert_eq!(note, recording(&[0.5; 12], 4));
        assert_eq!(note.seconds(), 3.0);
    }

    #[test]
    fn nothing_has_no_length() {
        let nothing = recording(&[], 8).at_rate(4);
        assert_eq!((nothing.rate, nothing.seconds()), (4, 0.0));
    }
}
