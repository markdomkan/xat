use super::*;
use crate::testing::{ANA, state};

#[test]
fn logging_out_forgets_the_account() {
    let mut st = state();
    st.status = Status::Connected;
    st.set_foreground(true);
    st.open_chat(Some(ANA));
    st.data.chat_mut(ANA);
    st.avatars
        .insert(ANA.into(), Avatar::Path("ana.jpg".into()));
    st.clear();
    assert!(st.data.chats.is_empty() && st.data.dirty && st.avatars.is_empty());
    assert_eq!(st.contact_to_follow(), None);
    assert_eq!(st.notifications.read, [ANA]);
    assert!(st.attention.foreground);
}
