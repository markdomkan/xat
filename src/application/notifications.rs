//! Which messages the user is told about while Xat is not in front.

use super::AppState;
use crate::domain::{is_broadcast, is_group};
use crate::texts::shown;

/// A message that did not arrive at once is only news for this long, in seconds.
const NEWS: i64 = 2 * 60;
/// Being mentioned or not is what decides for a muted chat: with `true` a mention is shown anyway.
const MENTIONS_BREAK_MUTE: bool = true;
/// Characters of the text. The systems show a few lines, and Windows refuses big notifications.
const MAX_TEXT: usize = 300;

#[derive(Debug, Clone, PartialEq)]
pub struct Notification {
    pub chat: String,
    /// Id of the message.
    pub id: String,
    pub chat_name: String,
    /// Who wrote it, in groups.
    pub sender: Option<String>,
    pub text: String,
}

/// What the app has to change in the notifications of the system.
#[derive(Debug, Default, PartialEq)]
pub struct Pending {
    /// Chats read here: their notifications are of no use now.
    pub read: Vec<String>,
    /// New ones, to show after removing those.
    pub show: Vec<Notification>,
}

/// A message arrived and is in the chat. `late` if it could have been waiting for a while: it was
/// sent while Xat was not connected, or could not be read at first.
pub fn received(st: &mut AppState, chat: &str, id: &str, late: bool) {
    let chat = st.data.canonical(chat);
    let now = st.now();
    if st.foreground || is_broadcast(&chat) || st.data.read_elsewhere.iter().any(|r| r == id) {
        return;
    }
    let Some(m) = st.data.find_msg(&chat, id) else {
        return;
    };
    if m.from_me || (late && now - m.ts > NEWS) {
        return;
    }
    let mentions_me = m.mentions.iter().any(|jid| st.data.is_me(jid));
    if st.data.is_muted(&chat, now) && !(MENTIONS_BREAK_MUTE && mentions_me) {
        return;
    }
    let m = st.data.named(m);
    let text = if m.text.is_empty() {
        m.headline()
    } else {
        shown(&m.text)
    };
    let notification = Notification {
        id: id.to_string(),
        chat_name: st.data.display_name(&chat),
        sender: is_group(&chat).then(|| st.data.sender_name(&m)),
        text: shorten(text),
        chat,
    };
    st.notifications.show.push(notification);
}

/// The user has read a chat.
pub fn read(st: &mut AppState, chat: &str) {
    st.notifications.show.retain(|n| n.chat != chat);
    st.notifications.read.push(chat.to_string());
}

fn shorten(text: String) -> String {
    match text.char_indices().nth(MAX_TEXT) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Mute;

    const ANA: &str = "34600000001@s.whatsapp.net";
    const GROUP: &str = "123@g.us";

    /// A message of Ana sent `age` seconds ago.
    fn receive(st: &mut AppState, chat: &str, text: &str, age: i64, late: bool) {
        let message = serde_json::json!({
            "id": "a", "from_me": false, "sender": null, "sender_jid": ANA,
            "text": text, "ts": st.now() - age
        });
        let message = serde_json::from_value(message).unwrap();
        st.data.push_message(chat, message, true);
        received(st, chat, "a", late);
    }

    #[test]
    fn a_new_message_shows_who_wrote_it_and_the_text() {
        let mut st = AppState::default();
        st.data.set_name(ANA, "Ana", true);
        st.data.chat_mut(GROUP).name = Some("Friends".into());
        receive(&mut st, ANA, "hello", 0, false);
        receive(&mut st, GROUP, "hello all", 0, false);
        let shown: Vec<_> = st
            .notifications
            .show
            .iter()
            .map(|n| (n.chat_name.as_str(), n.sender.as_deref(), n.text.as_str()))
            .collect();
        assert_eq!(
            shown,
            [
                ("Ana", None, "hello"),
                ("Friends", Some("Ana"), "hello all")
            ]
        );
    }

    #[test]
    fn nothing_is_shown_in_front_or_for_muted_chats_and_statuses() {
        let mut st = AppState::default();
        receive(&mut st, "status@broadcast", "hello", 0, false);
        let mute = Mute {
            until: Mute::FOREVER,
            changed: 1,
        };
        st.data.set_mute(GROUP, mute);
        receive(&mut st, GROUP, "hello", 0, false);
        st.foreground = true;
        receive(&mut st, ANA, "hello", 0, false);
        assert_eq!(st.notifications, Pending::default());
    }

    #[test]
    fn a_mention_of_me_is_shown_even_when_muted() {
        let mut st = AppState::default();
        st.data.me = vec!["34600000009@s.whatsapp.net".into(), "9@lid".into()];
        st.data.set_name(ANA, "Ana", true);
        let mute = Mute {
            until: Mute::FOREVER,
            changed: 1,
        };
        st.data.set_mute(GROUP, mute);
        for (id, mentioned) in [("other", ANA), ("me", "9@lid")] {
            let message = serde_json::json!({
                "id": id, "from_me": false, "sender": null, "sender_jid": ANA,
                "text": "look @9", "mentions": [mentioned], "ts": st.now()
            });
            let message = serde_json::from_value(message).unwrap();
            st.data.push_message(GROUP, message, true);
            received(&mut st, GROUP, id, false);
        }
        let shown: Vec<_> = st.notifications.show.iter().map(|n| &n.id).collect();
        assert_eq!(shown, ["me"]);
        assert_eq!(st.notifications.show[0].text, "look @You");
    }

    #[test]
    fn our_own_messages_are_not_shown() {
        let mut st = AppState::default();
        let mine = serde_json::json!({
            "id": "a", "from_me": true, "sender": null, "text": "hi", "ts": st.now()
        });
        st.data
            .push_message(ANA, serde_json::from_value(mine).unwrap(), true);
        received(&mut st, ANA, "a", false);
        assert!(st.notifications.show.is_empty());
    }

    #[test]
    fn what_arrives_late_is_shown_only_if_it_is_recent() {
        for (age, late, shown) in [(3600, true, 0), (30, true, 1), (3600, false, 1)] {
            let mut st = AppState::default();
            receive(&mut st, ANA, "hello", age, late);
            assert_eq!(st.notifications.show.len(), shown, "{age} {late}");
        }
    }

    #[test]
    fn reading_a_chat_removes_its_notifications() {
        let mut st = AppState::default();
        receive(&mut st, ANA, "hello", 0, false);
        receive(&mut st, GROUP, "hello", 0, false);
        st.foreground = true;
        st.read_chat(ANA);
        assert_eq!(st.notifications.read, [ANA]);
        assert_eq!(st.notifications.show.len(), 1);
        assert_eq!(st.notifications.show[0].chat, GROUP);
    }

    #[test]
    fn long_texts_are_cut_between_characters() {
        assert_eq!(shorten("é".repeat(MAX_TEXT)), "é".repeat(MAX_TEXT));
        let cut = shorten("é".repeat(MAX_TEXT + 1));
        assert_eq!(cut, "é".repeat(MAX_TEXT) + "…");
    }
}
