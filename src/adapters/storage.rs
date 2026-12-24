//! Xat's folder, with the pictures and files of the messages. The chats are in `chats_db`.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub fn media_dir() -> PathBuf {
    let dir = data_dir().join("media");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn avatar_dir() -> PathBuf {
    let dir = data_dir().join("avatars");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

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

/// Delete what an account left in Xat's folder besides its session: pictures, files of the
/// messages and copies of damaged chats.
pub fn remove_account_files(dir: &Path) {
    for folder in ["media", "avatars"] {
        let _ = std::fs::remove_dir_all(dir.join(folder));
    }
    let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
    for entry in entries {
        if entry
            .file_name()
            .to_string_lossy()
            .starts_with("chats.damaged-")
        {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        remove_account_files(dir.path());
        let left: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(left, ["other.txt"]);
    }

    #[test]
    fn file_names_have_no_special_characters() {
        assert_eq!(safe_name("a/b:c@d.jpg"), "a_b_c_d.jpg");
    }
}
