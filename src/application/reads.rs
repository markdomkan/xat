//! Keeping the read chats the same on every device of the account.

use super::attention::ReadMessage;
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
    let chat = st.data.people.canonical(chat);
    if st.data.marked_read_on_another_device(&chat, until) {
        notifications::read(st, &chat);
    }
}

/// Messages of a chat that were read here.
pub fn unsent(chat: &str, messages: Vec<ReadMessage>) -> Vec<UnsentRead> {
    let read = |(id, sender)| UnsentRead {
        chat: chat.to_string(),
        id,
        sender,
    };
    messages.into_iter().map(read).collect()
}

/// Tell the channel that these messages were read here. What cannot be sent is kept.
pub async fn send(cx: &Context, read_receipts: &dyn ReadReceipts, reads: Vec<UnsentRead>) {
    // One receipt for each person who wrote them.
    let mut by_sender: HashMap<(String, Option<String>), Vec<String>> = HashMap::new();
    for read in reads {
        let key = (read.chat, read.sender);
        by_sender.entry(key).or_default().push(read.id);
    }
    for ((chat, sender), ids) in by_sender {
        let told = read_receipts.mark_read(&chat, sender.as_deref(), &ids);
        if let Err(e) = told.await {
            log::warn!("telling what was read failed, trying again on the next connection: {e}");
            let messages = ids.into_iter().map(|id| (id, sender.clone())).collect();
            cx.state().data.keep_unsent_reads(unsent(&chat, messages));
        }
    }
}

/// Send what was read while there was no connection.
pub async fn send_unsent(cx: &Context, read_receipts: &dyn ReadReceipts) {
    let reads = {
        let mut st = cx.state();
        if st.data.unsent_reads.is_empty() {
            return;
        }
        st.data.dirty = true;
        std::mem::take(&mut st.data.unsent_reads)
    };
    send(cx, read_receipts, reads).await;
}

#[cfg(test)]
#[path = "../../tests/unit/application/reads.rs"]
mod tests;
