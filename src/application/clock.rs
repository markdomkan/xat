//! The time by the clock of the channel: the one of this computer may be wrong.

const MAX_EARLY: usize = 32;

#[derive(Default)]
pub struct Clock {
    /// Seconds that the channel's clock is ahead of this computer's.
    offset: i64,
    /// Times of sent messages that the channel confirmed before we knew their final id.
    early: Vec<(String, i64)>,
}

impl Clock {
    /// Unix seconds, as far as we know.
    pub fn now(&self) -> i64 {
        chrono::Utc::now().timestamp() + self.offset
    }

    pub fn set(&mut self, now: i64) {
        self.offset = now - chrono::Utc::now().timestamp();
    }

    /// Keep the time of a message that nobody knows yet.
    pub fn keep_early(&mut self, id: &str, ts: i64) {
        // Edits and deletions are confirmed too, and never claimed: keep only a few.
        if self.early.len() == MAX_EARLY {
            self.early.remove(0);
        }
        self.early.push((id.to_string(), ts));
    }

    pub fn take_early(&mut self, id: &str) -> Option<i64> {
        let index = self.early.iter().position(|(early, _)| early == id)?;
        Some(self.early.remove(index).1)
    }

    /// The same clock for another account.
    pub fn without_messages(&self) -> Self {
        Self {
            offset: self.offset,
            early: Vec::new(),
        }
    }
}
