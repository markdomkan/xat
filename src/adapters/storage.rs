//! The folders with the pictures and files of the messages. The chats are in `chats_db`.

use std::ffi::OsString;
use std::path::PathBuf;

/// Make an id or jid safe to use as a file name.
pub fn safe_name(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Xat's folder. `XAT_DATA_DIR` chooses another one, so a test copy never opens the real chats.
pub fn data_dir() -> PathBuf {
    let dir = choose_dir(std::env::var_os("XAT_DATA_DIR"), dirs::data_dir());
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn choose_dir(chosen: Option<OsString>, system: Option<PathBuf>) -> PathBuf {
    match chosen {
        Some(dir) if !dir.is_empty() => dir.into(),
        _ => system.unwrap_or_else(|| PathBuf::from(".")).join("xat"),
    }
}

/// Where a channel keeps its files. The first one uses Xat's folder itself, as when it was the
/// only one.
#[derive(Clone)]
pub struct Folder(PathBuf);

impl Folder {
    pub fn new(path: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&path);
        Self(path)
    }

    pub fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// The files of the messages.
    pub fn media(&self) -> PathBuf {
        self.created("media")
    }

    pub fn pictures(&self) -> PathBuf {
        self.created("avatars")
    }

    fn created(&self, name: &str) -> PathBuf {
        let dir = self.0.join(name);
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    /// Delete what the account left besides its session and its chats: pictures, files of the
    /// messages and copies of damaged chats.
    pub fn clear(&self) {
        for folder in ["media", "avatars"] {
            let _ = std::fs::remove_dir_all(self.0.join(folder));
        }
        let entries = std::fs::read_dir(&self.0).into_iter().flatten().flatten();
        for entry in entries {
            let name = entry.file_name();
            if name.to_string_lossy().starts_with("chats.damaged-") {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn another_folder_can_be_chosen() {
        let system = || Some(PathBuf::from("system"));
        assert_eq!(choose_dir(None, system()), Path::new("system/xat"));
        assert_eq!(
            choose_dir(Some("".into()), system()),
            Path::new("system/xat")
        );
        assert_eq!(choose_dir(Some("test".into()), system()), Path::new("test"));
    }

    #[test]
    fn an_account_leaves_no_files_behind() {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join(name);
        for folder in ["media", "avatars"] {
            std::fs::create_dir(path(folder)).unwrap();
            std::fs::write(path(folder).join("a.jpg"), b"x").unwrap();
        }
        for file in ["chats.damaged-20260101-000000.json", "other.txt"] {
            std::fs::write(path(file), b"{}").unwrap();
        }
        // The one of another channel is inside, and stays.
        let other = Folder::new(path("other"));
        std::fs::write(other.media().join("b.jpg"), b"x").unwrap();
        Folder::new(dir.path().into()).clear();
        let mut left: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        left.sort();
        assert_eq!(left, ["other", "other.txt"]);
        assert!(other.media().join("b.jpg").exists());
    }

    #[test]
    fn file_names_have_no_special_characters() {
        assert_eq!(safe_name("a/b:c@d.jpg"), "a_b_c_d.jpg");
    }
}
