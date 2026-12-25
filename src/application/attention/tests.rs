use super::*;
use crate::testing::{ANA, ANA_ALIAS, BERTA, GROUP, HIDDEN, message, state};

/// In front and connected, with this chat open.
fn viewing(id: &str) -> AppState {
    let mut st = state();
    st.status = Status::Connected;
    st.set_foreground(true);
    assert!(st.open_chat(Some(id)));
    st
}

#[test]
fn the_open_contact_comes_and_goes() {
    let mut st = viewing(ANA);
    assert!(!st.is_online(ANA));
    st.set_contact_online(ANA, true);
    assert!(st.is_online(ANA));
    // Opened again to read a new message.
    assert!(!st.open_chat(Some(ANA)));
    assert!(st.is_online(ANA));
    st.set_contact_online(ANA, false);
    assert!(!st.is_online(ANA));
}

#[test]
fn only_the_open_contact_counts() {
    let mut st = viewing(ANA);
    st.set_contact_online(BERTA, true);
    assert!(!st.is_online(ANA) && !st.is_online(BERTA));
    st.set_contact_online(ANA, true);
    st.open_chat(Some(BERTA));
    assert!(!st.is_online(ANA) && !st.is_online(BERTA));
    // Back to the first one: unknown until the channel says it again.
    st.open_chat(Some(ANA));
    assert!(!st.is_online(ANA));
}

#[test]
fn a_contact_is_known_without_the_number_too() {
    let mut st = viewing(ANA);
    st.data.add_alias(ANA_ALIAS, ANA);
    st.set_contact_online(ANA_ALIAS, true);
    assert!(st.is_online(ANA));
}

#[test]
fn nobody_is_online_without_connection() {
    let mut st = viewing(ANA);
    st.set_contact_online(ANA, true);
    st.status = Status::Disconnected(String::new());
    assert!(!st.is_online(ANA));
    st.forget_contact_online();
    st.status = Status::Connected;
    assert!(!st.is_online(ANA));
}

#[test]
fn only_people_are_followed_and_only_in_front() {
    assert_eq!(viewing(ANA).contact_to_follow().as_deref(), Some(ANA));
    assert_eq!(viewing(GROUP).contact_to_follow(), None);
    assert_eq!(viewing(HIDDEN).contact_to_follow(), None);
    let mut st = viewing(ANA);
    st.data.people.me = vec![ANA.into()];
    assert_eq!(st.contact_to_follow(), None);
    let mut st = viewing(ANA);
    st.set_foreground(false);
    assert_eq!(st.contact_to_follow(), None);
}

#[test]
fn messages_are_read_only_in_front() {
    let mut st = state();
    st.data.push_message(ANA, message("old", 1), false);
    st.data.push_message(ANA, message("new", 2), true);

    assert_eq!(st.read_chat(ANA), None);
    assert_eq!(st.data.chats[ANA].unread, 1);
    st.set_foreground(true);
    assert_eq!(st.read_chat(ANA), Some(vec![("new".to_string(), None)]));
    assert_eq!(st.data.chats[ANA].unread, 0);
    assert_eq!(st.read_chat(ANA), None);
}
