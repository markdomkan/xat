//! Stand-ins for where the notes of each version are, and for what remembers the last one seen.

use crate::application::ports::{NotesError, PublishedNotes, SeenVersion};
use crate::domain::{ReleaseNotes, Version};
use std::sync::Mutex;

pub struct FakeNotes(Option<Vec<ReleaseNotes>>);

impl FakeNotes {
    pub fn of(versions: &[&str]) -> Self {
        let notes = versions.iter().map(|number| ReleaseNotes {
            version: Version::parse(number).unwrap(),
            summary: String::new(),
            sections: Vec::new(),
        });
        Self(Some(notes.collect()))
    }

    pub fn unreachable() -> Self {
        Self(None)
    }
}

impl PublishedNotes for FakeNotes {
    fn fetch(&self) -> Result<Vec<ReleaseNotes>, NotesError> {
        self.0.clone().ok_or_else(|| NotesError("offline".into()))
    }
}

pub struct FakeSeenVersion(Mutex<Option<Version>>);

impl FakeSeenVersion {
    pub fn new(version: Option<&str>) -> Self {
        Self(Mutex::new(version.and_then(Version::parse)))
    }

    pub fn written(&self) -> Option<Version> {
        *self.0.lock().unwrap()
    }
}

impl SeenVersion for FakeSeenVersion {
    fn read(&self) -> Option<Version> {
        self.written()
    }

    fn write(&self, version: Version) {
        *self.0.lock().unwrap() = Some(version);
    }
}
