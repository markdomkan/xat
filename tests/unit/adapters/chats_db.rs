use super::*;
use crate::domain::Message;
use serde_json::Value;

const GROUP: &str = "123@g.us";
/// Invented chats with every kind of message, as 0.6.0 writes them. Do not update the file
/// when the format changes: people still have files like this one.
const OLD: &str = include_str!("../../../tests/testdata/chats-0.6.0.json");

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
        let file = match damage_json {
            true => &repository.old_json,
            false => &repository.file,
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
