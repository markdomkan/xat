//! The last version whose notes were seen, in a file of its own: logging out keeps it.

use crate::application::ports::SeenVersion;
use crate::domain::Version;
use std::path::PathBuf;

pub struct SeenVersionFile(pub PathBuf);

impl SeenVersion for SeenVersionFile {
    fn read(&self) -> Option<Version> {
        Version::parse(std::fs::read_to_string(&self.0).ok()?.trim())
    }

    fn write(&self, version: Version) {
        if let Err(e) = std::fs::write(&self.0, version.to_string()) {
            log::warn!("cannot save which news were seen: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_is_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let file = SeenVersionFile(dir.path().join("seen"));
        assert_eq!(file.read(), None);
        let version = Version::parse("1.2.3").unwrap();
        file.write(version);
        assert_eq!(file.read(), Some(version));
    }
}
