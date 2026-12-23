//! Xat's folder: the chats in a small JSON file (WhatsApp only sends the full history once,
//! right after pairing), and the pictures and files of the messages.

use crate::application::ports::{ChatRepository, LoadError, SaveError};
use crate::domain::Chats;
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
/// messages and copies of chats. The chats themselves are saved empty.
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

/// The chats, in a JSON file.
pub struct JsonChats {
    file: PathBuf,
}

impl JsonChats {
    pub fn new(file: PathBuf) -> Self {
        Self { file }
    }

    /// The file in Xat's folder.
    pub fn in_data_dir() -> Self {
        Self::new(data_dir().join("chats.json"))
    }
}

impl ChatRepository for JsonChats {
    fn load(&self) -> Result<Chats, LoadError> {
        read_chats(&self.file).map_err(|e| {
            log::error!("could not read {}: {e}", self.file.display());
            match keep_damaged(&self.file) {
                Ok(copy) => LoadError::Damaged {
                    copy: copy
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                },
                Err(e) => LoadError::Unreadable(e.to_string()),
            }
        })
    }

    fn save(&self, chats: &Chats) -> Result<(), SaveError> {
        write_chats(&self.file, chats).map_err(|e| SaveError(e.to_string()))
    }
}

/// The saved chats, or nothing on the first run.
fn read_chats(file: &Path) -> anyhow::Result<Chats> {
    match std::fs::read(file) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Chats::default()),
        Err(e) => Err(e.into()),
    }
}

/// Written to a temporary file first, so a crash never leaves half a file.
fn write_chats(file: &Path, data: &Chats) -> anyhow::Result<()> {
    let tmp = file.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec(data)?)?;
    std::fs::rename(tmp, file)?;
    Ok(())
}

/// Copy a file that can't be read next to itself, before the next save replaces it.
fn keep_damaged(file: &Path) -> std::io::Result<PathBuf> {
    let now = chrono::Utc::now().format("%Y%m%d-%H%M%S");
    let copy = file.with_file_name(format!("chats.damaged-{now}.json"));
    std::fs::copy(file, &copy)?;
    Ok(copy)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GROUP: &str = "123@g.us";

    fn folder() -> (tempfile::TempDir, JsonChats) {
        let dir = tempfile::tempdir().unwrap();
        let chats = JsonChats::new(dir.path().join("chats.json"));
        (dir, chats)
    }

    fn with_unread(unread: u32) -> Chats {
        let mut chats = Chats::default();
        chats.chat_mut(GROUP).unread = unread;
        chats
    }

    #[test]
    fn the_first_run_starts_empty() {
        let (_dir, repository) = folder();
        assert!(repository.load().unwrap().chats.is_empty());
    }

    #[test]
    fn saved_chats_come_back() {
        let (_dir, repository) = folder();
        repository.save(&with_unread(3)).unwrap();
        let chats = repository.load().unwrap();
        assert_eq!(chats.chats[GROUP].unread, 3);
        assert!(!chats.dirty);
    }

    #[test]
    fn a_damaged_file_is_copied_before_it_is_replaced() {
        let (dir, repository) = folder();
        let damaged = b"{\"chats\": {\"cut";
        std::fs::write(&repository.file, damaged).unwrap();
        let Err(LoadError::Damaged { copy }) = repository.load() else {
            panic!("the file should be reported as damaged");
        };
        repository.save(&with_unread(1)).unwrap();
        assert_eq!(std::fs::read(dir.path().join(copy)).unwrap(), damaged);
        assert_eq!(repository.load().unwrap().chats[GROUP].unread, 1);
    }

    /// A folder in place of the file can be neither read nor copied.
    #[test]
    fn a_file_that_cannot_be_copied_is_unreadable() {
        let (_dir, repository) = folder();
        std::fs::create_dir(&repository.file).unwrap();
        assert!(matches!(repository.load(), Err(LoadError::Unreadable(_))));
    }

    #[test]
    fn a_missing_folder_makes_saving_fail() {
        let (dir, _) = folder();
        let repository = JsonChats::new(dir.path().join("missing/chats.json"));
        assert!(repository.save(&Chats::default()).is_err());
    }

    /// The first versions saved neither media, quotes, links nor our own jids.
    #[test]
    fn reads_chats_saved_by_the_first_versions() {
        let old = r#"{"chats":{"123@g.us":{"jid":"123@g.us","name":"Group","unread":2,"last_ts":5,
            "messages":[{"id":"a","from_me":false,"sender":"Ana","text":"hello","ts":5}]}},
            "names":{},"lid_to_pn":{}}"#;
        let data: Chats = serde_json::from_str(old).unwrap();
        let m = &data.chats[GROUP].messages[0];
        assert_eq!(
            (m.text.as_str(), m.sender.as_deref()),
            ("hello", Some("Ana"))
        );
        assert!(m.media.is_none() && m.quote.is_none() && m.link.is_none() && !m.deleted);
        assert!(m.reactions.is_empty());
    }

    /// Invented chats with every kind of message, as 0.6.0 writes them. Do not update the file when
    /// the format changes: people still have files like this one.
    #[test]
    fn nothing_saved_by_0_6_0_is_lost() {
        let (_dir, repository) = folder();
        let old = include_str!("testdata/chats-0.6.0.json");
        std::fs::write(&repository.file, old).unwrap();
        repository.save(&repository.load().unwrap()).unwrap();

        let saved = std::fs::read_to_string(&repository.file).unwrap();
        let json = |text: &str| serde_json::from_str::<serde_json::Value>(text).unwrap();
        assert_eq!(json(&saved), json(old));
    }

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
        let (dir, _) = folder();
        let path = |name: &str| dir.path().join(name);
        for folder in ["media", "avatars"] {
            std::fs::create_dir(path(folder)).unwrap();
            std::fs::write(path(folder).join("a.jpg"), b"x").unwrap();
        }
        for file in ["chats.damaged-20260101-000000.json", "chats.json"] {
            std::fs::write(path(file), b"{}").unwrap();
        }
        remove_account_files(dir.path());
        let left: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(left, ["chats.json"]);
    }

    #[test]
    fn file_names_have_no_special_characters() {
        assert_eq!(safe_name("a/b:c@d.jpg"), "a_b_c_d.jpg");
    }
}
