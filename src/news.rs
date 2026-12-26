//! What is new in Xat, shown once after it updates. It is about Xat itself and not about chats,
//! so it is apart from their domain: it only uses the texts.

mod notes;
mod releases;
mod seen_file;

pub use notes::{Change, NewsSection, Notes, ReleaseNotes, Version, newest_up_to, unseen};
pub use releases::GitHubReleases;
pub use seen_file::SeenVersionFile;

use std::sync::{Arc, Mutex};

/// Where the notes of each version of Xat are published. Blocking.
pub trait PublishedNotes: Send + Sync {
    fn fetch(&self) -> Result<Vec<ReleaseNotes>, NotesError>;
}

/// The last version whose notes the user has seen. It outlives the accounts.
pub trait SeenVersion: Send + Sync {
    fn read(&self) -> Option<Version>;
    fn write(&self, version: Version);
}

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct NotesError(pub String);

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

    /// Bring back the notes of this version to read them again, or those of the one before while
    /// its own are not published, and say whether there are any. Blocking.
    pub fn recall(&self) -> bool {
        let Some(current) = self.current else {
            return false;
        };
        match self.published.fetch() {
            Ok(published) => {
                let notes = newest_up_to(published, current);
                let found = notes.is_some();
                *self.pending.lock().unwrap() = notes.into_iter().collect();
                found
            }
            Err(e) => {
                log::info!("no notes to read again: {e}");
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
        // The newest on screen: notes read again can be older than this version.
        if let Some(newest) = pending.first().map(|notes| notes.version) {
            pending.clear();
            if self.seen.read().is_none_or(|seen| seen < newest) {
                self.seen.write(newest);
            }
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
    fn seen_notes_can_be_read_again() {
        let run = run(FakeNotes::of(&["0.7.0", "0.8.0"]), Some("0.8.0"), true);
        assert!(run.news.recall());
        assert_eq!(run.news.pending()[0].version.to_string(), "0.8.0");
        run.news.dismiss();
        assert!(run.news.pending().is_empty());
    }

    #[test]
    fn reading_older_notes_leaves_the_new_ones_unseen() {
        let run = run(FakeNotes::of(&["0.7.0"]), Some("0.6.0"), true);
        assert!(run.news.recall());
        run.news.dismiss();
        assert_eq!(run.seen.written(), Version::parse("0.7.0"));
    }

    #[test]
    fn there_is_nothing_to_read_again_without_a_connection() {
        assert!(
            !run(FakeNotes::unreachable(), Some("0.8.0"), true)
                .news
                .recall()
        );
    }

    #[test]
    fn notes_that_cannot_be_read_are_looked_for_again() {
        let run = run(FakeNotes::unreachable(), Some("0.7.0"), true);
        assert!(!run.news.check());
        run.news.dismiss();
        assert_eq!(run.seen.written(), Version::parse("0.7.0"));
    }
}
