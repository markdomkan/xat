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
#[path = "../../tests/unit/domain/recording.rs"]
mod tests;
