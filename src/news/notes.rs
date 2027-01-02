//! What is new in each version of Xat, and which of it the user has not seen yet.

use crate::texts::Language;

/// A version that is published to everyone, such as `1.2.3`. The ones to try out are not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    major: u32,
    minor: u32,
    patch: u32,
}

impl Version {
    pub fn parse(text: &str) -> Option<Self> {
        let mut numbers = text.split('.').map(|number| number.parse().ok());
        let version = Self {
            major: numbers.next()??,
            minor: numbers.next()??,
            patch: numbers.next()??,
        };
        numbers.next().is_none().then_some(version)
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseNotes {
    pub version: Version,
    /// For a language they were not written in. Every release has these: in English, or in
    /// Spanish if it is an old one without it.
    pub fallback: Notes,
    pub translations: Vec<(Language, Notes)>,
}

impl ReleaseNotes {
    pub fn in_language(self, language: Language) -> Notes {
        let translated = self
            .translations
            .into_iter()
            .find(|(written, _)| *written == language);
        translated.map_or(self.fallback, |(_, notes)| notes)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Notes {
    /// What the version is about, in a sentence or two. Empty if it does not say.
    pub summary: String,
    pub sections: Vec<NewsSection>,
}

/// Changes of one kind, such as what has been fixed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewsSection {
    pub title: String,
    pub changes: Vec<Change>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// What the change is about, in a few words. Empty if it does not say.
    pub subject: String,
    pub detail: String,
}

/// The notes of every version up to `current`, the newest first.
pub fn up_to(published: Vec<ReleaseNotes>, current: Version) -> Vec<ReleaseNotes> {
    let mut notes: Vec<_> = published
        .into_iter()
        .filter(|notes| notes.version <= current)
        .collect();
    notes.sort_by_key(|notes| std::cmp::Reverse(notes.version));
    notes
}

/// The notes to show after updating to `current`: nothing while its own are not published.
pub fn after_updating(published: Vec<ReleaseNotes>, current: Version) -> Vec<ReleaseNotes> {
    let mut notes = up_to(published, current);
    if notes.first().is_none_or(|newest| newest.version != current) {
        notes.clear();
    }
    notes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    fn published(numbers: &[&str]) -> Vec<ReleaseNotes> {
        numbers
            .iter()
            .map(|number| ReleaseNotes {
                version: version(number),
                fallback: Notes::default(),
                translations: Vec::new(),
            })
            .collect()
    }

    fn numbers(notes: Vec<ReleaseNotes>) -> Vec<String> {
        notes
            .iter()
            .map(|notes| notes.version.to_string())
            .collect()
    }

    #[test]
    fn only_published_versions_have_a_number() {
        assert_eq!(version("0.10.2").to_string(), "0.10.2");
        assert!(version("0.10.0") > version("0.9.9"));
        for other in ["1.2", "1.2.3.4", "1.2.3-beta.1", "test"] {
            assert_eq!(Version::parse(other), None);
        }
    }

    #[test]
    fn every_version_up_to_the_current_one_is_listed_newest_first() {
        let all = published(&["0.6.0", "0.8.0", "0.7.0", "0.9.0"]);
        assert_eq!(
            numbers(after_updating(all, version("0.8.0"))),
            ["0.8.0", "0.7.0", "0.6.0"]
        );
    }

    #[test]
    fn a_language_without_a_translation_gets_the_fallback() {
        let notes = |summary: &str| Notes {
            summary: summary.into(),
            sections: Vec::new(),
        };
        let release = ReleaseNotes {
            version: version("0.8.0"),
            fallback: notes("hello"),
            translations: vec![(Language::Spanish, notes("hola"))],
        };
        assert_eq!(
            release.clone().in_language(Language::Spanish),
            notes("hola")
        );
        assert_eq!(release.in_language(Language::Catalan), notes("hello"));
    }

    #[test]
    fn notes_read_again_leave_out_the_newer_versions() {
        let all = published(&["0.8.0", "0.7.0", "0.9.0"]);
        assert_eq!(numbers(up_to(all, version("0.8.1"))), ["0.8.0", "0.7.0"]);
    }

    #[test]
    fn nothing_is_shown_until_the_current_one_is_published() {
        let old = published(&["0.6.0", "0.7.0"]);
        assert!(after_updating(old, version("0.8.0")).is_empty());
    }
}
