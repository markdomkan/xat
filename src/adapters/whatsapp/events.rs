//! What WhatsApp tells us: connection changes, new messages, names and pictures.

use super::client::Account;
use super::ids::{id, learn_lid};
use super::messages::{ingest_history, live, undecryptable};
use super::mutes;
use crate::application::commands::{Context, Shared};
use crate::application::{Status, incoming, presence, reads};
use crate::domain::Chats;
use crate::texts::{TextKey, localized};
use std::sync::Arc;
use std::time::Duration;
use whatsapp_rust::prelude::*;
use whatsapp_rust::types::events::{MarkChatAsReadUpdate, Receipt};
use whatsapp_rust::types::presence::ReceiptType;

const AFTER_NAME_CHANGE: Duration = Duration::from_secs(2);

fn set_status(state: &Shared, status: Status) {
    state.lock().unwrap().status = status;
}

pub async fn handle(cx: &Context, event: &Event, client: &Arc<Client>) {
    let state = &cx.state;
    match event {
        Event::PairingQrCode(q) => {
            let now = chrono::Utc::now().timestamp();
            state
                .lock()
                .unwrap()
                .show_qr(q.code.clone(), q.timeout, now);
        }
        Event::PairingQrCodesExhausted(_) => set_status(state, Status::QrExpired),
        Event::PairSuccess(_) => set_status(state, Status::Syncing),
        Event::Connected(_) => {
            {
                let mut st = state.lock().unwrap();
                let me: Vec<String> = [client.pn(), client.lid()]
                    .into_iter()
                    .flatten()
                    .map(|j| id(&j))
                    .collect();
                if !me.is_empty() && st.data.me != me {
                    st.data.me = me;
                    st.data.dirty = true;
                }
                if st.status != Status::Syncing || !st.data.chats.is_empty() {
                    st.status = Status::Connected;
                }
            }
            let (groups_client, state) = (client.clone(), state.clone());
            tokio::spawn(async move { refresh_groups(&groups_client, &state).await });
            let (mutes_client, state) = (client.clone(), cx.state.clone());
            tokio::spawn(async move { mutes::fetch(&mutes_client, &state).await });
            reads::send_unsent(cx, &Account(client.clone())).await;
            // The library has just announced us as online, whether Xat is in front or not.
            presence::announce(cx, &Account(client.clone())).await;
        }
        // The library announces us as online right after this too, but it does not say when.
        Event::SelfPushNameUpdated(_) => {
            tokio::time::sleep(AFTER_NAME_CHANGE).await;
            presence::announce(cx, &Account(client.clone())).await;
        }
        Event::OfflineSyncCompleted(_) => set_status(state, Status::Connected),
        Event::Disconnected(_) => {
            let mut st = state.lock().unwrap();
            st.status = Status::Disconnected(localized(TextKey::Reconnecting));
            st.forget_contact_online();
        }
        Event::Presence(p) => {
            let mut st = state.lock().unwrap();
            st.set_contact_online(&id(&p.from), !p.unavailable);
        }
        Event::LoggedOut(_) => {
            let mut st = state.lock().unwrap();
            st.clear();
            st.save();
            st.status = Status::LoggedOut;
        }
        Event::Messages(batch) => {
            let mut st = state.lock().unwrap();
            for m in batch.iter() {
                for event in live(&m.message, &m.info) {
                    incoming::apply(&mut st, event);
                }
            }
            if st.status == Status::Syncing {
                st.status = Status::Connected;
            }
        }
        Event::ServerAck(ack) => {
            if let Some(ts) = ack.timestamp.map(|t| t.timestamp()) {
                let mut st = state.lock().unwrap();
                st.set_clock(ts);
                if ack.class.as_deref() == Some("message") && ack.error.is_none() {
                    st.confirm_time(&ack.id, ts);
                }
            }
        }
        Event::Receipt(receipt) => {
            let mut st = state.lock().unwrap();
            if read_by_us(&st.data, receipt) {
                reads::on_another_device(&mut st, &receipt.message_ids);
            }
        }
        Event::MarkChatAsReadUpdate(update) => {
            if let Some(until) = marked_read_until(update) {
                let chat = id(&update.jid);
                reads::marked_on_another_device(&mut state.lock().unwrap(), &chat, until);
            }
        }
        Event::UndecryptableMessage(failed) => {
            let mut st = state.lock().unwrap();
            for event in undecryptable(failed) {
                incoming::apply(&mut st, event);
            }
        }
        Event::HistorySync(h) => {
            let h = h.clone();
            let bg_state = state.clone();
            // Decoding multi-MB history chunks is CPU work: keep it off the async workers.
            let _ = tokio::task::spawn_blocking(move || {
                if let Some(sync) = h.get() {
                    ingest_history(&mut bg_state.lock().unwrap(), sync);
                }
            })
            .await;
            let mut st = state.lock().unwrap();
            if st.status == Status::Syncing {
                st.status = Status::Connected;
            }
        }
        Event::GroupUpdate(_) => {
            let (client, state) = (client.clone(), state.clone());
            tokio::spawn(async move { refresh_groups(&client, &state).await });
        }
        Event::PictureUpdate(p) => {
            // Force a re-fetch next time the avatar is shown.
            let jid = id(&p.jid);
            cx.files.forget_picture(&jid);
            state.lock().unwrap().avatars.remove(&jid);
        }
        Event::ContactUpdate(c) => {
            let mut st = state.lock().unwrap();
            let a = &c.action;
            if let (Some(lid), Some(pn)) = (&a.lid_jid, &a.pn_jid) {
                learn_lid(&mut st.data, lid, pn);
            }
            let name = a
                .full_name
                .as_deref()
                .or(a.first_name.as_deref())
                .unwrap_or("");
            st.data.set_name(&id(&c.jid), name, true);
        }
        Event::MuteUpdate(update) => mutes::apply(&mut state.lock().unwrap().data, update),
        Event::PushNameUpdate(p) => {
            state
                .lock()
                .unwrap()
                .data
                .set_name(&id(&p.jid), &p.new_push_name, false);
        }
        _ => {}
    }
}

/// Whether the receipt says that another device of this account read messages. The other
/// receipts say what others did with ours.
fn read_by_us(chats: &Chats, receipt: &Receipt) -> bool {
    match receipt.r#type {
        ReceiptType::ReadSelf => true,
        ReceiptType::Read => chats.is_me(&id(&receipt.source.sender)),
        _ => false,
    }
}

/// Up to when a chat was marked as read, if it was not marked as unread.
fn marked_read_until(update: &MarkChatAsReadUpdate) -> Option<i64> {
    if update.action.read != Some(true) {
        return None;
    }
    let range = update.action.message_range.as_option();
    let last = range.and_then(|r| r.last_message_timestamp);
    Some(last.unwrap_or_else(|| update.timestamp.timestamp()))
}

/// Load all group names and participants in one request.
async fn refresh_groups(client: &Client, state: &Shared) {
    match client.groups().get_participating().await {
        Ok(groups) => {
            let mut st = state.lock().unwrap();
            for (jid, meta) in groups {
                let mut members = Vec::new();
                for p in &meta.participants {
                    let member = id(&p.jid);
                    // Messages and contacts may know them by number, the group by LID.
                    if let Some(pn) = &p.phone_number
                        && st.data.canonical(&member) == member
                    {
                        learn_lid(&mut st.data, &member, &id(pn));
                    }
                    members.push(member);
                }
                st.members.insert(id(&jid), members);
                if !meta.subject.is_empty() {
                    let chat = st.data.chat_mut(&id(&jid));
                    chat.name = Some(meta.subject.clone());
                }
            }
        }
        Err(e) => log::warn!("fetching groups failed: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use whatsapp_rust::types::message::MessageSource;

    const ME: &str = "34600000009@s.whatsapp.net";
    const ANA: &str = "34600000001@s.whatsapp.net";

    fn receipt(sender: &str, kind: ReceiptType) -> Receipt {
        Receipt::builder()
            .source(MessageSource {
                chat: sender.parse().unwrap(),
                sender: sender.parse().unwrap(),
                ..Default::default()
            })
            .message_ids(vec!["a".into()])
            .timestamp(chrono::DateTime::from_timestamp(1, 0).unwrap())
            .r#type(kind)
            .offline(false)
            .build()
    }

    #[test]
    fn only_our_own_read_receipts_mean_that_we_read() {
        let chats = Chats {
            me: vec![ME.into()],
            ..Default::default()
        };
        let mine = "34600000009:3@s.whatsapp.net";
        assert!(read_by_us(&chats, &receipt(mine, ReceiptType::Read)));
        // With read receipts turned off the other person is not told.
        assert!(read_by_us(&chats, &receipt(ANA, ReceiptType::ReadSelf)));
        assert!(!read_by_us(&chats, &receipt(ANA, ReceiptType::Read)));
        assert!(!read_by_us(&chats, &receipt(mine, ReceiptType::Delivered)));
    }
}
