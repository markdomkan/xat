use super::*;
use crate::domain::Mute;
use crate::testing::{ANA, GROUP, HIDDEN, ME, message, mine, state};

/// A message of Ana sent `age` seconds ago.
fn receive(st: &mut AppState, chat: &str, text: &str, age: i64, late: bool) {
    let message = Message {
        sender_id: Some(ANA.into()),
        text: text.into(),
        ..message("a", st.now() - age)
    };
    st.data.push_message(chat, message, true);
    received(st, chat, "a", late);
}

#[test]
fn a_new_message_shows_who_wrote_it_and_the_text() {
    let mut st = state();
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
    let mut st = state();
    receive(&mut st, HIDDEN, "hello", 0, false);
    let mute = Mute {
        until: Mute::FOREVER,
        changed: 1,
    };
    st.data.set_mute(GROUP, mute);
    receive(&mut st, GROUP, "hello", 0, false);
    st.set_foreground(true);
    receive(&mut st, ANA, "hello", 0, false);
    assert_eq!(st.notifications, Pending::default());
}

#[test]
fn a_mention_of_me_is_shown_even_when_muted() {
    let mut st = state();
    st.data.people.me = vec![ME.into(), "9".into()];
    st.data.set_name(ANA, "Ana", true);
    let mute = Mute {
        until: Mute::FOREVER,
        changed: 1,
    };
    st.data.set_mute(GROUP, mute);
    for (id, mentioned) in [("other", ANA), ("me", "9")] {
        let message = Message {
            sender_id: Some(ANA.into()),
            text: "look @9".into(),
            mentions: vec![mentioned.into()],
            ..message(id, st.now())
        };
        st.data.push_message(GROUP, message, true);
        received(&mut st, GROUP, id, false);
    }
    let shown: Vec<_> = st.notifications.show.iter().map(|n| &n.id).collect();
    assert_eq!(shown, ["me"]);
    assert_eq!(st.notifications.show[0].text, "look @You");
}

#[test]
fn our_own_messages_are_not_shown() {
    let mut st = state();
    let now = st.now();
    st.data.push_message(ANA, mine("a", now), true);
    received(&mut st, ANA, "a", false);
    assert!(st.notifications.show.is_empty());
}

#[test]
fn what_arrives_late_is_shown_only_if_it_is_recent() {
    for (age, late, shown) in [(3600, true, 0), (30, true, 1), (3600, false, 1)] {
        let mut st = state();
        receive(&mut st, ANA, "hello", age, late);
        assert_eq!(st.notifications.show.len(), shown, "{age} {late}");
    }
}

#[test]
fn reading_a_chat_removes_its_notifications() {
    let mut st = state();
    receive(&mut st, ANA, "hello", 0, false);
    receive(&mut st, GROUP, "hello", 0, false);
    st.set_foreground(true);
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
