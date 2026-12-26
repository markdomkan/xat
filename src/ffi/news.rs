//! What is new, after an update.

use super::Core;
use crate::news::{Change, NewsSection, ReleaseNotes};
use crate::texts::{Language, language};

#[derive(uniffi::Record, Clone)]
pub struct ReleaseItem {
    pub version: String,
    /// Empty if the version does not say what it is about.
    pub summary: String,
    pub sections: Vec<NewsSectionItem>,
}

#[derive(uniffi::Record, Clone)]
pub struct NewsSectionItem {
    pub title: String,
    pub changes: Vec<ChangeItem>,
}

#[derive(uniffi::Record, Clone)]
pub struct ChangeItem {
    /// Empty if the change does not have one.
    pub subject: String,
    pub detail: String,
}

impl ReleaseItem {
    fn new(release: ReleaseNotes, language: Language) -> Self {
        let version = release.version.to_string();
        let notes = release.in_language(language);
        Self {
            version,
            summary: notes.summary,
            sections: notes.sections.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<NewsSection> for NewsSectionItem {
    fn from(section: NewsSection) -> Self {
        Self {
            title: section.title,
            changes: section.changes.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<Change> for ChangeItem {
    fn from(change: Change) -> Self {
        Self {
            subject: change.subject,
            detail: change.detail,
        }
    }
}

#[uniffi::export]
impl Core {
    /// What is new since the last version the user saw, the newest first. Empty when there is
    /// nothing to show.
    pub fn news(&self) -> Vec<ReleaseItem> {
        let language = language();
        let pending = self.news.pending().into_iter();
        pending
            .map(|release| ReleaseItem::new(release, language))
            .collect()
    }

    /// Show the notes of this version again. Blocking: it asks the network. False when they
    /// cannot be read.
    pub fn recall_news(&self) -> bool {
        self.news.recall()
    }

    pub fn dismiss_news(&self) {
        self.news.dismiss();
    }
}
