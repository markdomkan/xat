//! What is new, after an update.

use super::Core;
use crate::domain::{Change, NewsSection, ReleaseNotes};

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

impl From<ReleaseNotes> for ReleaseItem {
    fn from(notes: ReleaseNotes) -> Self {
        Self {
            version: notes.version.to_string(),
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
        self.news.pending().into_iter().map(Into::into).collect()
    }

    pub fn dismiss_news(&self) {
        self.news.dismiss();
    }
}
