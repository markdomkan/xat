//! What WhatsApp tells us: connection changes, new messages, names and pictures.

use super::client::Account;
use super::ids::{id, same_person};
use super::messages::{history, live, undecryptable};
use super::mutes;
use crate::application::commands::Context;
use crate::application::incoming::Incoming;
use crate::application::{presence, reads};
use std::sync::Arc;
use std::time::Duration;
use whatsapp_rust::prelude::*;
use whatsapp_rust::types::events::{MarkChatAsReadUpdate, Receipt};
use whatsapp_rust::types::presence::ReceiptType;

const AFTER_NAME_CHANGE: Duration = Duration::from_secs(2);

pub async fn handle(cx: &Context, event: &Event, client: &Arc<Client>) {
    match event {
        Event::Connected(_) => {
            let me = [client.pn(), client.lid()].into_iter().flatten();
            cx.receive(vec![Incoming::Connected {
                me: me.map(|jid| id(&jid)).collect(),
            }]);
            tokio::spawn(refresh_groups(cx.clone(), client.clone()));
            tokio::spawn(mutes::fetch(cx.clone(), client.clone()));
            reads::send_unsent(cx, &Account(client.clone())).await;
            // The library has just announced us as online, whether Xat is in front or not.
            presence::announce(cx, &Account(client.clone())).await;
        }
        // The library announces us as online right after this too, but it does not say when.
        Event::SelfPushNameUpdated(_) => {
            tokio::time::sleep(AFTER_NAME_CHANGE).await;
            presence::announce(cx, &Account(client.clone())).await;
        }
        Event::HistorySync(h) => {
            let (h, cx) = (h.clone(), cx.clone());
            // Decoding multi-MB history chunks is CPU work: keep it off the async workers.
            let _ = tokio::task::spawn_blocking(move || {
                let mut events = h.get().map(history).unwrap_or_default();
                events.push(Incoming::UpToDate);
                cx.receive(events);
            })
            .await;
        }
        Event::GroupUpdate(_) => {
            tokio::spawn(refresh_groups(cx.clone(), client.clone()));
        }
        _ => {
            let events = read(event);
            if !events.is_empty() {
                cx.receive(events);
            }
        }
    }
}

/// What an event of the library says, when nothing else has to be asked.
fn read(event: &Event) -> Vec<Incoming> {
    let one = match event {
        Event::PairingQrCode(q) => Incoming::Qr {
            code: q.code.clone(),
            lasts: q.timeout,
        },
        Event::PairingQrCodesExhausted(_) => Incoming::QrExpired,
        Event::PairSuccess(_) => Incoming::Linked,
        Event::OfflineSyncCompleted(_) => Incoming::UpToDate,
        Event::Disconnected(_) => Incoming::Disconnected { reason: None },
        Event::LoggedOut(_) => Incoming::LoggedOut,
        Event::Presence(p) => Incoming::Online {
            id: id(&p.from),
            online: !p.unavailable,
        },
        Event::Messages(batch) => {
            let messages = batch.iter().flat_map(|m| live(&m.message, &m.info));
            return messages.chain([Incoming::UpToDate]).collect();
        }
        Event::UndecryptableMessage(failed) => return undecryptable(failed),
        Event::ServerAck(ack) => {
            let Some(now) = ack.timestamp.map(|t| t.timestamp()) else {
                return Vec::new();
            };
            let mut events = vec![Incoming::Clock { now }];
            if ack.class.as_deref() == Some("message") && ack.error.is_none() {
                let id = ack.id.to_string();
                events.push(Incoming::Delivered { id, ts: now });
            }
            return events;
        }
        Event::Receipt(receipt) => return read_receipt(receipt).into_iter().collect(),
        Event::MarkChatAsReadUpdate(update) => {
            let marked = marked_read_until(update).map(|until| Incoming::MarkedRead {
                chat: id(&update.jid),
                until,
            });
            return marked.into_iter().collect();
        }
        Event::DeleteMessageForMeUpdate(deleted) => Incoming::DeletedForMe {
            chat: id(&deleted.chat_jid),
            id: deleted.message_id.clone(),
        },
        Event::PictureUpdate(p) => Incoming::PictureChanged { id: id(&p.jid) },
        Event::ContactUpdate(c) => {
            let a = &c.action;
            let name = a.full_name.as_ref().or(a.first_name.as_ref());
            let mut events = Vec::new();
            if let (Some(lid), Some(pn)) = (&a.lid_jid, &a.pn_jid) {
                events.extend(same_person(lid, pn));
            }
            events.push(Incoming::ContactName {
                id: id(&c.jid),
                name: name.cloned().unwrap_or_default(),
            });
            return events;
        }
        Event::MuteUpdate(update) => mutes::muted(update),
        Event::PushNameUpdate(p) => Incoming::OwnName {
            id: id(&p.jid),
            name: p.new_push_name.clone(),
        },
        _ => return Vec::new(),
    };
    vec![one]
}

fn read_receipt(receipt: &Receipt) -> Option<Incoming> {
    let who = match receipt.r#type {
        ReceiptType::ReadSelf => None,
        ReceiptType::Read => Some(id(&receipt.source.sender)),
        _ => return None,
    };
    let ids = receipt.message_ids.iter().map(|id| id.to_string());
    Some(Incoming::Read {
        ids: ids.collect(),
        who,
    })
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
async fn refresh_groups(cx: Context, client: Arc<Client>) {
    match client.groups().get_participating().await {
        Ok(groups) => {
            let mut events = Vec::new();
            for (jid, meta) in groups {
                // Messages and contacts may know them by number, the group by LID.
                events.extend(meta.participants.iter().filter_map(|p| {
                    let pn = p.phone_number.as_ref()?;
                    same_person(&id(&p.jid), &id(pn))
                }));
                events.push(Incoming::Group {
                    id: id(&jid),
                    name: Some(meta.subject.clone()).filter(|s| !s.is_empty()),
                    members: meta.participants.iter().map(|p| id(&p.jid)).collect(),
                });
            }
            cx.receive(events);
        }
        Err(e) => log::warn!("fetching groups failed: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::incoming;
    use whatsapp_rust::types::events::DeleteMessageForMeUpdate;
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
    fn a_message_deleted_for_me_on_the_phone_goes_away() {
        let mut st = crate::application::fakes::state();
        for chat in [ANA, "120363000000000001@g.us"] {
            for id in ["a", "b"] {
                let msg = serde_json::json!({
                    "id": id, "from_me": false, "sender": null, "text": "hello", "ts": 1
                });
                st.data
                    .push_message(chat, serde_json::from_value(msg).unwrap(), false);
            }
            let deleted = DeleteMessageForMeUpdate::builder()
                .chat_jid(chat.parse().unwrap())
                .message_id("a".into())
                .from_me(false)
                .timestamp(chrono::DateTime::from_timestamp(1, 0).unwrap())
                .action(Default::default())
                .from_full_sync(false)
                .build();
            incoming::apply_all(&mut st, read(&Event::DeleteMessageForMeUpdate(deleted)));
            let left: Vec<_> = st.data.chats[chat].messages.iter().map(|m| &m.id).collect();
            assert_eq!(left, ["b"]);
        }
    }

    #[test]
    fn a_read_receipt_says_who_read() {
        let who = |receipt: &Receipt| match read_receipt(receipt) {
            Some(Incoming::Read { who, .. }) => Some(who),
            _ => None,
        };
        let mine = "34600000009:3@s.whatsapp.net";
        assert_eq!(
            who(&receipt(mine, ReceiptType::Read)),
            Some(Some(ME.into()))
        );
        // With read receipts turned off the other person is not told.
        assert_eq!(who(&receipt(ANA, ReceiptType::ReadSelf)), Some(None));
        assert_eq!(who(&receipt(mine, ReceiptType::Delivered)), None);
    }
}
