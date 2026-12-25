//! What is new, shown once after Xat updates.

use super::ports::{PublishedNotes, SeenVersion};
use crate::domain::{ReleaseNotes, Version, unseen};
use std::sync::{Arc, Mutex};

pub struct News {
    published: Arc<dyn PublishedNotes>,
    seen: Arc<dyn SeenVersion>,
    /// None for a version that is only to be tried out: it has nothing to tell.
    current: Option<Version>,
    /// Whether Xat was in use before this run: a new user has not updated from anything.
    was_in_use: bool,
    pending: Mutex<Vec<ReleaseNotes>>,
}

impl News {
    pub fn new(
        published: Arc<dyn PublishedNotes>,
        seen: Arc<dyn SeenVersion>,
        current: &str,
        was_in_use: bool,
    ) -> Self {
        Self {
            published,
            seen,
            current: Version::parse(current),
            was_in_use,
            pending: Mutex::default(),
        }
    }

    /// Look for notes to show, and say whether there are any. Blocking. When they cannot be
    /// read it looks again the next time Xat starts.
    pub fn check(&self) -> bool {
        let Some(current) = self.current else {
            return false;
        };
        let last_seen = self.seen.read();
        if last_seen.is_none() && !self.was_in_use {
            self.seen.write(current);
            return false;
        }
        if last_seen.is_some_and(|seen| seen >= current) {
            return false;
        }
        match self.published.fetch() {
            Ok(published) => {
                let notes = unseen(published, last_seen, current);
                let found = !notes.is_empty();
                *self.pending.lock().unwrap() = notes;
                found
            }
            Err(e) => {
                log::info!("no notes of the new version: {e}");
                false
            }
        }
    }

    pub fn pending(&self) -> Vec<ReleaseNotes> {
        self.pending.lock().unwrap().clone()
    }

    /// The user has seen them.
    pub fn dismiss(&self) {
        let mut pending = self.pending.lock().unwrap();
        if let Some(current) = self.current
            && !pending.is_empty()
        {
            pending.clear();
            self.seen.write(current);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{FakeNotes, FakeSeenVersion};

    struct Run {
        news: News,
        seen: Arc<FakeSeenVersion>,
    }

    fn run(published: FakeNotes, last_seen: Option<&str>, was_in_use: bool) -> Run {
        let seen = Arc::new(FakeSeenVersion::new(last_seen));
        let news = News::new(Arc::new(published), seen.clone(), "0.8.0", was_in_use);
        Run { news, seen }
    }

    #[test]
    fn after_an_update_the_notes_stay_until_they_are_seen() {
        let run = run(FakeNotes::of(&["0.8.0"]), Some("0.7.0"), true);
        assert!(run.news.check());
        assert_eq!(run.news.pending().len(), 1);
        assert_eq!(run.seen.written(), Version::parse("0.7.0"));
        run.news.dismiss();
        assert!(run.news.pending().is_empty());
        assert_eq!(run.seen.written(), Version::parse("0.8.0"));
        assert!(!run.news.check());
    }

    #[test]
    fn a_new_user_is_told_nothing() {
        let run = run(FakeNotes::of(&["0.8.0"]), None, false);
        assert!(!run.news.check());
        assert_eq!(run.seen.written(), Version::parse("0.8.0"));
    }

    #[test]
    fn who_updates_from_a_version_without_news_is_told() {
        assert!(run(FakeNotes::of(&["0.8.0"]), None, true).news.check());
    }

    #[test]
    fn notes_that_cannot_be_read_are_looked_for_again() {
        let run = run(FakeNotes::unreachable(), Some("0.7.0"), true);
        assert!(!run.news.check());
        run.news.dismiss();
        assert_eq!(run.seen.written(), Version::parse("0.7.0"));
    }
}
