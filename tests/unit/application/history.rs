use super::*;
use crate::testing::{ANA, message, state};

fn with_messages(texts: &[&str]) -> AppState {
    let mut st = state();
    st.status = Status::Connected;
    for (i, text) in texts.iter().enumerate() {
        let message = Message {
            text: text.to_string(),
            ..message(&format!("m{i}"), i as i64)
        };
        st.data.push_message(ANA, message, false);
    }
    st
}

fn asked(st: &mut AppState) -> Vec<String> {
    let pages = to_repair(st, ANA);
    pages.into_iter().map(|page| page.before.id).collect()
}

#[test]
fn a_chat_is_completed_once_and_only_when_connected() {
    let mut st = with_messages(&["hello"; 120]);
    st.status = Status::Starting;
    assert!(asked(&mut st).is_empty());
    st.status = Status::Connected;
    assert_eq!(asked(&mut st), ["m119", "m69"]);
    assert!(asked(&mut st).is_empty());
}

#[test]
fn our_own_times_wait_for_a_received_message() {
    let mut st = with_messages(&["hello"]);
    let chat = st.data.chat_mut(ANA);
    chat.messages[0].from_me = true;
    asked(&mut st);
    assert!(!st.data.chats[ANA].completed.times);
    st.data.chat_mut(ANA).messages[0].from_me = false;
    assert_eq!(asked(&mut st), ["m0"]);
    assert!(asked(&mut st).is_empty());
}

#[test]
fn lost_media_is_asked_from_the_newest_to_the_oldest() {
    let mut texts = vec!["hello"; 200];
    texts[10] = "📷 Photo";
    texts[130] = "📷 Photo";
    let mut st = with_messages(&texts);
    st.status = Status::Starting;
    assert_eq!(asked(&mut st), ["m131", "m81", "m31"]);
    assert!(asked(&mut st).is_empty());
}
