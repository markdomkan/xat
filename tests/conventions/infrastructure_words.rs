//! The domain and the application name nothing of the outside, not even in the comments: another
//! channel or another database must not make their words false.

use crate::repository::{SourceFile, check, example, files, names, numbered};

const INFRASTRUCTURE: &[&str] = &[
    "whatsapp",
    "jid",
    "lid",
    // How a channel lets the user in is only a code to scan for the others.
    "qr",
    "sqlite",
    "sql",
    "json",
    "whisper",
    "uniffi",
    "swift",
    "swiftui",
    "winui",
    "csharp",
    "cloudflare",
    "websocket",
];
/// How `WhatsApp` calls an identifier. Only its adapter, and what was saved with that name, know it.
const IDENTIFIER_OF_WHATSAPP: &[&str] = &["jid"];

/// The words of a name: `open_chat` and `openChat` have `open` and `chat`.
fn words(name: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut was_lowercase = false;
    for c in name.chars() {
        if c == '_' || (c.is_uppercase() && was_lowercase) {
            words.push(String::new());
        }
        if c != '_' {
            words.last_mut().unwrap().extend(c.to_lowercase());
        }
        was_lowercase = c.is_lowercase();
    }
    words
}

fn mentions(file: &SourceFile, forbidden: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for (number, line) in numbered(&file.text) {
        for name in names(line) {
            let whole = name.to_lowercase();
            let parts = words(name);
            let is = |word: &&&str| whole == **word || parts.iter().any(|part| part == **word);
            if let Some(word) = forbidden.iter().find(is) {
                found.push(format!("line {number} names `{word}`"));
            }
        }
    }
    found
}

#[test]
fn the_inside_does_not_name_the_infrastructure() {
    let inside = [
        "src/domain",
        "src/application",
        "server/src/domain",
        "server/src/application",
    ];
    check(
        &files(&inside, &[".rs", ".ts"]),
        |file| mentions(file, INFRASTRUCTURE),
        "Say what it means for a chat of any channel, or move it to its adapter.",
    );
}

#[test]
fn the_apps_do_not_name_the_identifiers_of_a_channel() {
    check(
        &files(
            &["src/ffi", "macos/Sources", "macos/Tests", "windows"],
            &[".rs", ".swift", ".cs", ".xaml"],
        ),
        |file| mentions(file, IDENTIFIER_OF_WHATSAPP),
        "Call it `chat` or `id`.",
    );
}

#[test]
fn a_word_is_found_in_a_comment_and_inside_a_name() {
    let of = |line| mentions(&example("a.rs", line), INFRASTRUCTURE);
    assert_eq!(of("/// Like WhatsApp does."), ["line 1 names `whatsapp`"]);
    assert_eq!(of("fn f(chat_jid: &str)"), ["line 1 names `jid`"]);
    assert_eq!(of("let chatJid = 1;"), ["line 1 names `jid`"]);
}

#[test]
fn a_word_inside_another_one_is_not_it() {
    let of = |line| mentions(&example("a.rs", line), INFRASTRUCTURE);
    assert!(of("let valid = slide.is_solid(); // swiftly").is_empty());
}
