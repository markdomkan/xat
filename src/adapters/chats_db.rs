//! The chats of a channel, in an SQLite file. Up to 0.6.0 they were in `chats.json`, which is
//! imported once and left as it was, so going back to that version still works.

mod records;

use self::records::{AccountRecord, ChatRecord, MessageRecord, OldFile};
use crate::application::ports::{ChatRepository, LoadError, SaveError};
use crate::domain::{Chat, Chats};
use rusqlite::{Connection, ErrorCode, params};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Saved in the file as its `user_version`. A new file has 0, and only then is `chats.json` read.
const VERSION: i64 = 1;

/// What is not in a column of its own is JSON (see `records`). The messages are in the order of
/// their chat.
const TABLES: &str = "
    CREATE TABLE account (data TEXT NOT NULL);
    CREATE TABLE chats (id TEXT PRIMARY KEY, data TEXT NOT NULL);
    CREATE TABLE messages (chat TEXT NOT NULL, id TEXT NOT NULL, ts INTEGER NOT NULL, data TEXT NOT NULL);
    CREATE INDEX messages_of_chat ON messages (chat);
";

pub struct ChatsDb {
    file: PathBuf,
    old_json: PathBuf,
    /// `None` until the chats are loaded, or if they cannot be.
    db: Mutex<Option<Connection>>,
}

impl ChatsDb {
    pub fn new(file: PathBuf, old_json: PathBuf) -> Self {
        Self {
            file,
            old_json,
            db: Mutex::default(),
        }
    }

    /// Open the file and leave it ready. `first` are the chats to start with if it is new.
    fn open(&self, first: impl FnOnce() -> anyhow::Result<Chats>) -> anyhow::Result<Connection> {
        let mut db = Connection::open(&self.file)?;
        // What is deleted must not stay in the file.
        db.pragma_update(None, "secure_delete", true)?;
        let version: i64 = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
        anyhow::ensure!(version <= VERSION, "they are from a newer version of Xat");
        if version == 0 {
            let first = first()?;
            // All or nothing: if it is cut short, the next time starts again.
            let tx = db.transaction()?;
            tx.execute_batch(TABLES)?;
            write(&tx, &first)?;
            tx.pragma_update(None, "user_version", VERSION)?;
            tx.commit()?;
        }
        Ok(db)
    }

    /// `reading` ends as the file that gave the error, if there is one.
    fn try_load<'a>(&'a self, reading: &mut &'a Path) -> anyhow::Result<(Connection, Chats)> {
        let db = self.open(|| {
            *reading = &self.old_json;
            let old = read_json(&self.old_json)?;
            *reading = &self.file;
            Ok(old)
        })?;
        let chats = read(&db)?;
        Ok((db, chats))
    }
}

impl ChatRepository for ChatsDb {
    fn load(&self) -> Result<Chats, LoadError> {
        let mut db = self.db.lock().unwrap();
        let mut reading = self.file.as_path();
        let error = match self.try_load(&mut reading) {
            Ok((opened, chats)) => {
                *db = Some(opened);
                return Ok(chats);
            }
            Err(e) => e,
        };
        log::error!("could not read {}: {error}", reading.display());
        if !is_damage(&error) {
            return Err(LoadError::Unreadable(error.to_string()));
        }
        // Start again without them, but keep them aside.
        let start_again = || {
            let copy = keep_damaged(reading)?;
            remove(&self.file)?;
            anyhow::Ok((copy, self.open(|| Ok(Chats::default()))?))
        };
        let (copy, opened) = start_again().map_err(|e| LoadError::Unreadable(e.to_string()))?;
        *db = Some(opened);
        Err(LoadError::Damaged { copy })
    }

    fn save(&self, chats: &Chats) -> Result<(), SaveError> {
        let mut db = self.db.lock().unwrap();
        let db = db
            .as_mut()
            .ok_or_else(|| SaveError("the file is not open".into()))?;
        let mut save = || {
            let tx = db.transaction()?;
            write(&tx, chats)?;
            anyhow::Ok(tx.commit()?)
        };
        save().map_err(|e| SaveError(e.to_string()))
    }

    fn clear(&self) -> Result<(), SaveError> {
        let mut db = self.db.lock().unwrap();
        // Windows does not delete open files.
        *db = None;
        let clear = || {
            remove(&self.old_json)?;
            remove(&self.file)?;
            self.open(|| Ok(Chats::default()))
        };
        *db = Some(clear().map_err(|e| SaveError(e.to_string()))?);
        Ok(())
    }
}

fn read(db: &Connection) -> anyhow::Result<Chats> {
    let account = db.query_row("SELECT data FROM account", [], |row| row.get(0))?;
    let account: AccountRecord = parse(account)?;
    let mut all = read_chats(db)?;
    read_messages(db, &mut all)?;
    let mut chats = Chats {
        chats: all.into_values().collect(),
        ..account.into()
    };
    chats.saved();
    Ok(chats)
}

fn read_chats(db: &Connection) -> anyhow::Result<HashMap<String, Chat>> {
    let mut query = db.prepare("SELECT id, data FROM chats")?;
    let rows = query.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let chat = |row: rusqlite::Result<(String, String)>| {
        let (id, data) = row?;
        let chat: ChatRecord = parse(data)?;
        Ok((id, chat.into()))
    };
    rows.map(chat).collect()
}

/// Adds its messages to each chat.
fn read_messages(db: &Connection, chats: &mut HashMap<String, Chat>) -> anyhow::Result<()> {
    let mut query = db.prepare("SELECT chat, data FROM messages ORDER BY rowid")?;
    let rows = query.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    for row in rows {
        let (chat, data): (String, String) = row?;
        let message: MessageRecord = parse(data)?;
        if let Some(chat) = chats.get_mut(&chat) {
            chat.messages.push(message.into());
        }
    }
    Ok(())
}

fn parse<T: serde::de::DeserializeOwned>(json: String) -> serde_json::Result<T> {
    serde_json::from_str(&json)
}

/// Replaces what the file has of the chats that changed.
fn write(db: &Connection, chats: &Chats) -> anyhow::Result<()> {
    let account = serde_json::to_string(&AccountRecord::from(chats))?;
    db.execute("DELETE FROM account", [])?;
    db.execute("INSERT INTO account VALUES (?1)", [account])?;
    for id in chats.chats.changed() {
        db.execute("DELETE FROM chats WHERE id = ?1", [id])?;
        db.execute("DELETE FROM messages WHERE chat = ?1", [id])?;
        if let Some(chat) = chats.chats.get(id) {
            write_chat(db, id, chat)?;
        }
    }
    Ok(())
}

fn write_chat(db: &Connection, id: &str, chat: &Chat) -> anyhow::Result<()> {
    let data = serde_json::to_string(&ChatRecord::from(chat))?;
    db.execute("INSERT INTO chats VALUES (?1, ?2)", [id, &data])?;
    let mut add_message = db.prepare("INSERT INTO messages VALUES (?1, ?2, ?3, ?4)")?;
    for m in &chat.messages {
        let data = serde_json::to_string(&MessageRecord::from(m.clone()))?;
        add_message.execute(params![id, m.id, m.ts, data])?;
    }
    Ok(())
}

/// The chats of 0.6.0 or older, or nothing if there are none.
fn read_json(file: &Path) -> anyhow::Result<Chats> {
    match std::fs::read(file) {
        Ok(bytes) => Ok(serde_json::from_slice::<OldFile>(&bytes)?.into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Chats::default()),
        Err(e) => Err(e.into()),
    }
}

/// Whether what is in the file makes no sense, and not that it could not be read.
fn is_damage(error: &anyhow::Error) -> bool {
    let code = error
        .downcast_ref::<rusqlite::Error>()
        .and_then(rusqlite::Error::sqlite_error_code);
    matches!(
        code,
        Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)
    ) || error.is::<serde_json::Error>()
}

/// Copy a file that makes no sense next to itself. Returns the name of the copy.
fn keep_damaged(file: &Path) -> std::io::Result<String> {
    let now = chrono::Utc::now().format("%Y%m%d-%H%M%S");
    let extension = file.extension().unwrap_or_default().to_string_lossy();
    let name = format!("chats.damaged-{now}.{extension}");
    std::fs::copy(file, file.with_file_name(&name))?;
    Ok(name)
}

fn remove(file: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(file) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Message;
    use serde_json::Value;

    const GROUP: &str = "123@g.us";
    /// Invented chats with every kind of message, as 0.6.0 writes them. Do not update the file
    /// when the format changes: people still have files like this one.
    const OLD: &str = include_str!("../../tests/testdata/chats-0.6.0.json");

    fn folder() -> (tempfile::TempDir, ChatsDb) {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join(name);
        let chats = ChatsDb::new(path("chats.db"), path("chats.json"));
        (dir, chats)
    }

    fn again(repository: ChatsDb) -> ChatsDb {
        ChatsDb::new(repository.file, repository.old_json)
    }

    fn with_unread(unread: u32) -> Chats {
        let mut chats = Chats::default();
        chats.chat_mut(GROUP).unread = unread;
        chats
    }

    /// Everything in the chats, in the format of 0.6.0.
    fn json(chats: &Chats) -> Value {
        let mut all = serde_json::to_value(AccountRecord::from(chats)).unwrap();
        all["chats"] = serde_json::json!({});
        for (id, chat) in chats.chats.iter() {
            all["chats"][id] = serde_json::to_value(ChatRecord::from(chat)).unwrap();
            let messages = chat.messages.iter().cloned().map(MessageRecord::from);
            let messages: Vec<_> = messages.collect();
            all["chats"][id]["messages"] = serde_json::to_value(messages).unwrap();
        }
        all
    }

    #[test]
    fn the_first_run_starts_empty() {
        let (_dir, repository) = folder();
        assert!(repository.load().unwrap().chats.is_empty());
    }

    #[test]
    fn saved_chats_come_back() {
        let (_dir, repository) = folder();
        repository.load().unwrap();
        repository.save(&with_unread(3)).unwrap();
        let chats = again(repository).load().unwrap();
        assert_eq!(chats.chats[GROUP].unread, 3);
        assert!(!chats.dirty);
    }

    #[test]
    fn nothing_saved_by_0_6_0_is_lost() {
        let (_dir, repository) = folder();
        std::fs::write(&repository.old_json, OLD).unwrap();
        let old: Value = serde_json::from_str(OLD).unwrap();
        let imported = repository.load().unwrap();
        assert_eq!(json(&imported), old);
        repository.save(&imported).unwrap();
        let repository = again(repository);
        assert_eq!(json(&repository.load().unwrap()), old);
        // 0.6.0 can still open its file.
        assert_eq!(std::fs::read_to_string(&repository.old_json).unwrap(), OLD);
    }

    /// Without its rows, the file only gets back what is written again.
    #[test]
    fn only_the_chats_that_changed_are_written() {
        let (_dir, repository) = folder();
        std::fs::write(&repository.old_json, OLD).unwrap();
        let mut chats = repository.load().unwrap();
        let db = repository.db.lock().unwrap().take().unwrap();
        db.execute_batch("DELETE FROM chats; DELETE FROM messages;")
            .unwrap();
        *repository.db.lock().unwrap() = Some(db);
        let changed = chats.chats.keys().next().unwrap().clone();
        chats.chat_mut(&changed).unread = 9;
        repository.save(&chats).unwrap();
        let saved = again(repository).load().unwrap();
        assert_eq!(saved.chats.keys().collect::<Vec<_>>(), [&changed]);
        assert_eq!(saved.chats[&changed].unread, 9);
        let messages = |chats: &Chats| chats.chats[&changed].messages.len();
        assert_eq!(messages(&saved), messages(&chats));
    }

    #[test]
    fn the_old_file_is_read_only_once() {
        let (_dir, repository) = folder();
        std::fs::write(&repository.old_json, OLD).unwrap();
        let mut chats = repository.load().unwrap();
        let gone = chats.chats.keys().next().unwrap().clone();
        chats.chats.remove(&gone);
        repository.save(&chats).unwrap();
        assert_eq!(json(&again(repository).load().unwrap()), json(&chats));
    }

    #[test]
    fn an_import_cut_short_starts_again() {
        let (_dir, repository) = folder();
        std::fs::write(&repository.old_json, OLD).unwrap();
        let cut = repository.open(|| anyhow::bail!("the computer turned off"));
        assert!(cut.is_err());
        let old: Value = serde_json::from_str(OLD).unwrap();
        assert_eq!(json(&repository.load().unwrap()), old);
    }

    #[test]
    fn a_damaged_file_is_copied_before_it_is_replaced() {
        for damage_json in [true, false] {
            let (dir, repository) = folder();
            let damaged = b"{\"chats\": {\"cut";
            let file = if damage_json {
                &repository.old_json
            } else {
                &repository.file
            };
            std::fs::write(file, damaged).unwrap();
            let Err(LoadError::Damaged { copy }) = repository.load() else {
                panic!("the file should be reported as damaged");
            };
            repository.save(&with_unread(1)).unwrap();
            assert_eq!(std::fs::read(dir.path().join(copy)).unwrap(), damaged);
            assert_eq!(again(repository).load().unwrap().chats[GROUP].unread, 1);
        }
    }

    #[test]
    fn chats_that_make_no_sense_are_copied_too() {
        let (dir, repository) = folder();
        std::fs::write(&repository.old_json, OLD).unwrap();
        repository.load().unwrap();
        let break_one = "UPDATE messages SET data = '{' WHERE rowid = 1";
        let db = repository.db.lock().unwrap().take().unwrap();
        db.execute(break_one, []).unwrap();
        drop(db);
        let Err(LoadError::Damaged { copy }) = repository.load() else {
            panic!("the file should be reported as damaged");
        };
        let copy = Connection::open(dir.path().join(copy)).unwrap();
        let count = copy.query_row("SELECT count(*) FROM messages", [], |r| r.get::<_, i64>(0));
        assert!(count.unwrap() > 1);
    }

    /// A folder in place of the file cannot be read, and a newer version may have saved more.
    #[test]
    fn chats_that_cannot_be_read_are_not_touched() {
        let (_dir, repository) = folder();
        std::fs::create_dir(&repository.file).unwrap();
        assert!(matches!(repository.load(), Err(LoadError::Unreadable(_))));

        let (_dir, repository) = folder();
        let newer = Connection::open(&repository.file).unwrap();
        newer
            .pragma_update(None, "user_version", VERSION + 1)
            .unwrap();
        assert!(matches!(repository.load(), Err(LoadError::Unreadable(_))));
        assert!(repository.save(&with_unread(1)).is_err());
    }

    #[test]
    fn logging_out_leaves_no_chats() {
        let (dir, repository) = folder();
        std::fs::write(&repository.old_json, OLD).unwrap();
        repository.load().unwrap();
        repository.clear().unwrap();
        repository.save(&with_unread(1)).unwrap();
        assert_eq!(again(repository).load().unwrap().chats.len(), 1);
        assert!(!dir.path().join("chats.json").exists());
    }

    #[test]
    fn a_deleted_message_leaves_no_trace_in_the_file() {
        let (_dir, repository) = folder();
        repository.load().unwrap();
        let mut chats = with_unread(0);
        let message = Message {
            id: "a".into(),
            text: "a secret".into(),
            ..Default::default()
        };
        chats.push_message(GROUP, message, false);
        repository.save(&chats).unwrap();
        let has_it = || {
            let bytes = std::fs::read(&repository.file).unwrap();
            bytes.windows(8).any(|text| text == b"a secret")
        };
        assert!(has_it());
        chats.apply_deletion(GROUP, "a");
        repository.save(&chats).unwrap();
        assert!(!has_it());
    }

    /// The first versions saved neither media, quotes, links nor our own ids.
    #[test]
    fn reads_chats_saved_by_the_first_versions() {
        let old = r#"{"chats":{"123@g.us":{"jid":"123@g.us","name":"Group","unread":2,"last_ts":5,
        "messages":[{"id":"a","from_me":false,"sender":"Ana","text":"hello","ts":5}]}},
        "names":{},"lid_to_pn":{}}"#;
        let (_dir, repository) = folder();
        std::fs::write(&repository.old_json, old).unwrap();
        let chats = repository.load().unwrap();
        let m = &chats.chats[GROUP].messages[0];
        assert_eq!(
            (m.text.as_str(), m.sender_name.as_deref()),
            ("hello", Some("Ana"))
        );
        assert!(m.media.is_none() && m.quote.is_none() && m.link.is_none() && !m.deleted);
        assert!(m.reactions.is_empty());
    }

    #[test]
    fn an_old_deleted_message_does_not_show_what_it_said() {
        let old = r#"{"chats":{"123@g.us":{"jid":"123@g.us","name":null,"unread":0,"last_ts":5,
        "messages":[{"id":"a","from_me":false,"sender":null,"text":"","ts":5,"deleted":true,
        "quote":{"id":"b","text":"question"},"link":{"url":"https://example.com"}}]}},
        "names":{},"lid_to_pn":{}}"#;
        let (_dir, repository) = folder();
        std::fs::write(&repository.old_json, old).unwrap();
        let chats = repository.load().unwrap();
        let m = &chats.chats[GROUP].messages[0];
        assert!(m.deleted && m.quote.is_none() && m.link.is_none());
    }
}
