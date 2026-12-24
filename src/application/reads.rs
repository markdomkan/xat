//! Keeping the read chats the same on every device of the account.

use super::commands::Context;
use super::ports::ReadReceipts;
use super::{AppState, notifications};
use crate::domain::UnsentRead;
use std::collections::HashMap;

/// Another device has read these messages.
pub fn on_another_device(st: &mut AppState, ids: &[String]) {
    for chat in st.data.read_on_another_device(ids) {
        notifications::read(st, &chat);
    }
}

/// Another device has marked a whole chat as read, up to the message of the time `until`.
pub fn marked_on_another_device(st: &mut AppState, chat: &str, until: i64) {
    let chat = st.data.canonical(chat);
    if st.data.marked_read_on_another_device(&chat, until) {
        notifications::read(st, &chat);
    }
}

/// Tell WhatsApp that these messages were read here. What cannot be sent is kept.
pub async fn send(cx: &Context, read_receipts: &dyn ReadReceipts, reads: Vec<UnsentRead>) {
    // WhatsApp requires one receipt for each sender in groups.
    let mut by_sender: HashMap<(String, Option<String>), Vec<String>> = HashMap::new();
    for read in reads {
        let key = (read.chat, read.sender);
        by_sender.entry(key).or_default().push(read.id);
    }
    for ((chat, sender), ids) in by_sender {
        if let Err(e) = read_receipts
            .mark_read(&chat, sender.as_deref(), &ids)
            .await
        {
            log::warn!("mark_as_read failed, trying again on the next connection: {e}");
            let unsent = ids.into_iter().map(|id| UnsentRead {
                chat: chat.clone(),
                id,
                sender: sender.clone(),
            });
            let mut st = cx.state.lock().unwrap();
            st.data.keep_unsent_reads(unsent.collect());
        }
    }
}

/// Send what was read while there was no connection.
pub async fn send_unsent(cx: &Context, read_receipts: &dyn ReadReceipts) {
    let reads = {
        let mut st = cx.state.lock().unwrap();
        if st.data.unsent_reads.is_empty() {
            return;
        }
        st.data.dirty = true;
        std::mem::take(&mut st.data.unsent_reads)
    };
    send(cx, read_receipts, reads).await;
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{FakeChannel, context};
    use super::*;
    use crate::application::fakes::state;

    const GROUP: &str = "123@g.us";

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
        let message = serde_json::json!({
            "id": "a", "from_me": false, "sender": null, "sender_jid": null,
            "text": "x", "ts": st.now()
        });
        let message = serde_json::from_value(message).unwrap();
        st.data.push_message(GROUP, message, true);
        notifications::received(&mut st, GROUP, "a", false);
        assert!(st.notifications.show.is_empty());
    }
}
