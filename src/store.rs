//! In-memory chat model shared between the WhatsApp backend and the UI,
//! persisted to a small JSON file so chats survive restarts (WhatsApp only
//! sends full history once, right after pairing).

use crate::domain::Chats;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq)]
pub enum Status {
    #[default]
    Starting,
    /// Waiting for the user to scan this QR payload with their phone.
    Qr(String),
    Syncing,
    Connected,
    Disconnected(String),
    LoggedOut,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Avatar {
    Loading,
    None,
    Path(String),
}

#[derive(Default)]
pub struct AppState {
    pub status: Status,
    pub data: Chats,
    /// Where `data` is saved; `None` keeps it in memory only.
    file: Option<PathBuf>,
    /// The file could be neither read nor copied, so saving would lose it.
    save_blocked: bool,
    /// Chat jid -> profile picture state (runtime only; files are cached on disk).
    pub avatars: HashMap<String, Avatar>,
    /// Message ids whose media is currently downloading.
    pub downloading: std::collections::HashSet<String>,
    /// The ones among them that expired and wait for the phone to upload them again.
    pub asking_phone: std::collections::HashSet<String>,
    /// Message ids whose download failed (so we don't retry in a loop).
    pub failed: std::collections::HashSet<String>,
    /// Transient error/info shown in the UI.
    pub toast: Option<String>,
    /// Link previews built for the composer, by link as written (runtime only).
    pub previews: HashMap<String, crate::preview::Preview>,
}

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

pub fn data_dir() -> PathBuf {
    let dir = dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("xat");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn chats_file() -> PathBuf {
    data_dir().join("chats.json")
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

impl AppState {
    pub fn load() -> Self {
        Self::load_from(chats_file())
    }

    fn load_from(file: PathBuf) -> Self {
        let mut state = Self::default();
        match read_chats(&file) {
            Ok(data) => state.data = data,
            Err(e) => {
                log::error!("could not read {}: {e}", file.display());
                match keep_damaged(&file) {
                    Ok(copy) => {
                        let name = copy.file_name().unwrap_or_default().to_string_lossy();
                        state.toast = Some(format!(
                            "Your saved chats could not be read. A copy was kept as {name}"
                        ));
                    }
                    Err(e) => {
                        log::error!("could not copy the damaged chats: {e}");
                        state.save_blocked = true;
                        state.toast = Some(
                            "Your saved chats could not be read. New messages will not be saved"
                                .into(),
                        );
                    }
                }
            }
        }
        state.file = Some(file);
        state
    }

    pub fn save(&mut self) {
        let Some(file) = &self.file else { return };
        if !self.data.dirty || self.save_blocked {
            return;
        }
        // On an error `dirty` stays set, so the next save tries again.
        match write_chats(file, &self.data) {
            Ok(()) => self.data.dirty = false,
            Err(e) => log::error!("failed to save chats: {e}"),
        }
    }

    /// Wipe everything (used after logout).
    pub fn clear(&mut self) {
        self.data = Chats {
            dirty: true,
            ..Default::default()
        };
        self.save_blocked = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Msg;

    const ANA: &str = "34600000001@s.whatsapp.net";
    const GROUP: &str = "123@g.us";

    fn msg(id: &str, ts: i64) -> Msg {
        serde_json::from_value(serde_json::json!({
            "id": id, "from_me": false, "sender": null, "text": format!("text {id}"), "ts": ts
        }))
        .unwrap()
    }

    fn ids(st: &AppState, chat: &str) -> Vec<String> {
        st.data.chats[chat]
            .messages
            .iter()
            .map(|m| m.id.clone())
            .collect()
    }

    #[test]
    fn saved_chats_come_back() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("chats.json");
        let mut st = AppState::load_from(file.clone());
        st.data.push_message(ANA, msg("a", 1), true);
        st.data.set_name(ANA, "Ana", true);
        st.save();
        assert!(!st.data.dirty);

        let st = AppState::load_from(file);
        assert_eq!(ids(&st, ANA), ["a"]);
        assert_eq!(st.data.chats[ANA].unread, 1);
        assert_eq!(st.data.display_name(ANA), "Ana");
    }

    #[test]
    fn damaged_chats_are_copied_before_saving_over_them() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("chats.json");
        std::fs::write(&file, b"{\"chats\": {\"cut").unwrap();

        let mut st = AppState::load_from(file.clone());
        assert!(
            st.toast
                .as_deref()
                .unwrap_or_default()
                .contains("could not be read")
        );
        st.data.push_message(ANA, msg("a", 1), true);
        st.save();

        assert_eq!(ids(&AppState::load_from(file), ANA), ["a"]);
        let copies: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.to_string_lossy().contains("damaged"))
            .collect();
        assert_eq!(copies.len(), 1);
        assert_eq!(std::fs::read(&copies[0]).unwrap(), b"{\"chats\": {\"cut");
    }

    /// A folder in place of the file can be neither read nor copied.
    #[test]
    fn nothing_is_saved_when_the_damaged_file_cannot_be_copied() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("chats.json");
        std::fs::create_dir(&file).unwrap();
        let mut st = AppState::load_from(file);
        st.data.push_message(ANA, msg("a", 1), true);
        st.save();
        assert!(st.data.dirty);
        assert!(st.toast.unwrap().contains("will not be saved"));
    }

    #[test]
    fn a_failed_save_is_tried_again() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("later");
        let mut st = AppState::load_from(folder.join("chats.json"));
        st.data.push_message(ANA, msg("a", 1), true);
        st.save();
        assert!(st.data.dirty);
        std::fs::create_dir(&folder).unwrap();
        st.save();
        assert!(!st.data.dirty);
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
    }

    #[test]
    fn file_names_have_no_special_characters() {
        assert_eq!(safe_name("a/b:c@d.jpg"), "a_b_c_d.jpg");
    }
}
