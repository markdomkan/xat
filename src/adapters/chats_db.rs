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
#[path = "../../tests/unit/adapters/chats_db.rs"]
mod tests;
