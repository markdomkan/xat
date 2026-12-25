use super::*;
use crate::testing::{FakeChannel, GROUP, context, message, state};

fn read(id: &str, sender: &str) -> UnsentRead {
    UnsentRead {
        chat: GROUP.into(),
        id: id.into(),
        sender: Some(sender.into()),
    }
}

#[tokio::test]
async fn read_receipts_are_grouped_by_sender() {
    let channel = FakeChannel::default();
    let reads = vec![read("1", "ana"), read("2", "pol"), read("3", "ana")];
    send(&context(), &channel, reads).await;
    let mut calls = channel.calls();
    calls.sort();
    assert_eq!(calls, ["read ana 1,3", "read pol 2"]);
}

#[tokio::test]
async fn what_is_read_without_connection_is_sent_later_once() {
    let cx = context();
    send(&cx, &FakeChannel::offline(), vec![read("1", "ana")]).await;
    let channel = FakeChannel::default();
    send_unsent(&cx, &channel).await;
    send_unsent(&cx, &channel).await;
    assert_eq!(channel.calls(), ["read ana 1"]);
}

#[test]
fn a_message_already_read_elsewhere_is_not_notified() {
    let mut st = state();
    on_another_device(&mut st, &["a".into()]);
    let now = st.now();
    st.data.push_message(GROUP, message("a", now), true);
    notifications::received(&mut st, GROUP, "a", false);
    assert!(st.notifications.show.is_empty());
}
