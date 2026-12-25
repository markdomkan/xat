use super::*;
use crate::testing::{ANA, FakeChannel, GROUP, context, message};

fn with_message(chat: &str, id: &str, from_me: bool) -> Context {
    let cx = context();
    let message = Message {
        from_me,
        sender_id: Some(ANA.into()),
        ..message(id, 1)
    };
    let mut st = cx.state();
    st.data.push_message(chat, message, false);
    drop(st);
    cx
}

fn choose(cx: &Context, chat: &str, emoji: &str) -> bool {
    toggle(&mut cx.state(), chat, "a", emoji)
}

/// Our reaction on screen.
fn mine(cx: &Context, chat: &str) -> String {
    let mut st = cx.state();
    let m = st.data.message_mut(chat, "a").unwrap();
    m.my_reaction().map_or(String::new(), |r| r.emoji.clone())
}

#[tokio::test]
async fn a_reaction_can_be_changed_and_removed() {
    let (cx, channel) = (with_message(GROUP, "a", false), FakeChannel::default());
    for (choice, shown) in [("👍", "👍"), ("❤️", "❤️"), ("❤", "")] {
        assert!(choose(&cx, GROUP, choice));
        assert_eq!(mine(&cx, GROUP), shown);
        send(&cx, &channel, GROUP, "a").await;
    }
    let sent = ["👍", "❤️", ""].map(|e| format!("react a of {ANA} {e:?}"));
    assert_eq!(channel.calls(), sent);
    assert!(cx.state().changing_reactions.is_empty());
}

#[tokio::test]
async fn our_own_messages_need_no_author() {
    let (cx, channel) = (with_message(GROUP, "a", true), FakeChannel::default());
    choose(&cx, GROUP, "👍");
    send(&cx, &channel, GROUP, "a").await;
    assert_eq!(channel.calls(), ["react a of - \"👍\""]);
}

#[tokio::test]
async fn after_quick_changes_only_the_last_one_is_sent() {
    let (cx, channel) = (with_message(ANA, "a", false), FakeChannel::default());
    choose(&cx, ANA, "👍");
    choose(&cx, ANA, "😂");
    send(&cx, &channel, ANA, "a").await;
    send(&cx, &channel, ANA, "a").await;
    assert_eq!(channel.calls().len(), 1);
    assert!(channel.calls()[0].contains("😂"));
}

#[tokio::test]
async fn a_reaction_that_fails_goes_back_to_the_one_the_channel_has() {
    let cx = with_message(ANA, "a", false);
    choose(&cx, ANA, "👍");
    send(&cx, &FakeChannel::default(), ANA, "a").await;
    choose(&cx, ANA, "😂");
    choose(&cx, ANA, "🙏");
    send(&cx, &FakeChannel::offline(), ANA, "a").await;
    assert_eq!(mine(&cx, ANA), "👍");
    assert!(cx.state().toast.is_some());
}

#[test]
fn messages_not_sent_yet_or_deleted_get_no_reaction() {
    let cx = with_message(ANA, "local-1", true);
    assert!(!toggle(&mut cx.state(), ANA, "local-1", "👍"));
    let cx = with_message(ANA, "a", false);
    cx.state().data.apply_deletion(ANA, "a");
    assert!(!choose(&cx, ANA, "👍"));
}
