use super::*;
use crate::application::Status;
use crate::testing::{ANA, ANA_ALIAS, ME, message, reaction, state};

fn received(id: &str) -> Incoming {
    Incoming::Message(Arrival {
        chat: ANA.into(),
        message: message(id, 1),
        late: false,
    })
}

#[test]
fn a_new_account_is_connected_when_its_chats_arrive() {
    let mut st = state();
    let me = vec![ME.to_string()];
    apply_all(
        &mut st,
        vec![
            ConnectionEvent::Linked.into(),
            ConnectionEvent::Connected { me }.into(),
        ],
    );
    assert_eq!(st.status, Status::Syncing);
    apply_all(
        &mut st,
        vec![received("a"), ConnectionEvent::UpToDate.into()],
    );
    assert_eq!(st.status, Status::Connected);
    assert_eq!(st.data.people.me, [ME]);
}

#[test]
fn only_what_the_user_read_is_read_here() {
    for (who, unread) in [(Some(ANA), 1), (Some(ME), 0), (None, 0)] {
        let mut st = state();
        st.data.people.me = vec![ME.into()];
        apply(&mut st, received("a"));
        let read = Incoming::Read {
            ids: vec!["a".into()],
            who: who.map(Into::into),
        };
        apply(&mut st, read);
        assert_eq!(st.data.chats[ANA].unread, unread);
    }
}

#[test]
fn logging_out_leaves_nothing() {
    let mut st = state();
    apply_all(
        &mut st,
        vec![received("a"), ConnectionEvent::LoggedOut.into()],
    );
    assert!(st.data.chats.is_empty());
    assert_eq!(st.status, Status::LoggedOut);
}

#[test]
fn an_edit_replaces_the_text_and_its_link() {
    let mut st = state();
    apply(&mut st, received("a"));
    st.data.message_mut(ANA, "a").unwrap().link = Some(LinkPreview::default());
    st.data.add_alias(ANA_ALIAS, ANA);
    let edit = Edit {
        chat: ANA_ALIAS.into(),
        id: "a".into(),
        text: "new".into(),
        mentions: Vec::new(),
        link: None,
    };
    apply(&mut st, Incoming::Edited(edit));
    let m = st.data.message(ANA, "a").unwrap();
    assert!(m.edited && m.text == "new" && m.link.is_none());
}

#[test]
fn our_reaction_from_another_device_cannot_be_undone_here() {
    let mut st = state();
    apply(&mut st, received("a"));
    st.changing_reactions.insert("a".into(), None);
    let react = |who, ts| Incoming::Reacted {
        chat: ANA.into(),
        id: "a".into(),
        reaction: reaction(who, "👍", ts),
    };
    apply(&mut st, react(Some(ANA), 1));
    assert!(st.changing_reactions.contains_key("a"));
    apply(&mut st, react(None, 2));
    assert!(st.changing_reactions.is_empty());
}

#[test]
fn a_summary_completes_its_chat() {
    let mut st = state();
    apply(&mut st, received("a"));
    let summary = |name: Option<&str>, unread, last_ts| {
        Incoming::ChatSummary(ChatSummary {
            chat: ANA.into(),
            name: name.map(Into::into),
            unread,
            last_ts,
        })
    };
    apply(&mut st, summary(Some("Ana"), Some(3), 9));
    apply(&mut st, summary(None, None, 5));
    let chat = &st.data.chats[ANA];
    assert_eq!(chat.name.as_deref(), Some("Ana"));
    assert_eq!((chat.unread, chat.last_ts), (3, 9));
}
