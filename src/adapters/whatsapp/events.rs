//! What WhatsApp tells us: connection changes, new messages, names and pictures.

use super::ids::{id, same_person};
use super::media::Thumbnails;
use super::messages::{history, live, undecryptable};
use super::{WhatsApp, mutes};
use crate::application::commands::Context;
use crate::application::connection::ConnectionEvent;
use crate::application::incoming::{Group, Incoming};
use crate::application::login::Request;
use crate::application::{presence, reads};
use std::sync::Arc;
use std::time::Duration;
use whatsapp_rust::features::GroupMetadata;
use whatsapp_rust::prelude::*;
use whatsapp_rust::types::events::{ContactUpdate, MarkChatAsReadUpdate, Receipt, ServerAck};
use whatsapp_rust::types::presence::ReceiptType;

const AFTER_NAME_CHANGE: Duration = Duration::from_secs(2);
/// WhatsApp gives six codes, and the ones after the first last 20 seconds each.
const LATER_QR_CODES: Duration = Duration::from_secs(5 * 20);

/// Tells Xat what happens in a connection.
#[derive(Clone)]
pub struct Listener {
    pub cx: Context,
    pub thumbnails: Thumbnails,
    pub channel: Arc<WhatsApp>,
}

impl Listener {
    pub async fn handle(&self, event: &Event, client: &Arc<Client>) {
        match event {
            Event::Connected(_) => self.connected(client).await,
            // The library announces us as online right after this too, but it does not say when.
            Event::SelfPushNameUpdated(_) => {
                tokio::time::sleep(AFTER_NAME_CHANGE).await;
                presence::announce(&self.cx, &*self.channel).await;
            }
            Event::HistorySync(sync) => {
                let (sync, listener) = (sync.clone(), self.clone());
                // Decoding multi-MB history chunks is CPU work: keep it off the async workers.
                let _ = tokio::task::spawn_blocking(move || {
                    let read = sync.get().map(|sync| history(sync, &listener.thumbnails));
                    let mut events = read.unwrap_or_default();
                    events.push(ConnectionEvent::UpToDate.into());
                    listener.cx.receive(events);
                })
                .await;
            }
            Event::GroupUpdate(_) => {
                tokio::spawn(refresh_groups(self.cx.clone(), client.clone()));
            }
            _ => {
                let events = read(event, &self.thumbnails);
                if !events.is_empty() {
                    self.cx.receive(events);
                }
            }
        }
    }

    async fn connected(&self, client: &Arc<Client>) {
        let (cx, channel) = (&self.cx, &*self.channel);
        let me = [client.pn(), client.lid()].into_iter().flatten();
        let me = me.map(|jid| id(&jid)).collect();
        cx.receive(vec![ConnectionEvent::Connected { me }.into()]);
        tokio::spawn(refresh_groups(cx.clone(), client.clone()));
        tokio::spawn(mutes::fetch(cx.clone(), client.clone()));
        reads::send_unsent(cx, channel).await;
        // The library has just announced us as online, whether Xat is in front or not.
        presence::announce(cx, channel).await;
    }
}

/// What an event of the library says, when nothing else has to be asked.
fn read(event: &Event, thumbnails: &Thumbnails) -> Vec<Incoming> {
    match event {
        Event::Messages(batch) => {
            let messages = batch.iter();
            let messages = messages.flat_map(|m| live(&m.message, &m.info, thumbnails));
            let up_to_date = [ConnectionEvent::UpToDate.into()];
            messages.chain(up_to_date).collect()
        }
        Event::UndecryptableMessage(failed) => undecryptable(failed),
        Event::ServerAck(ack) => acknowledged(ack),
        Event::Receipt(receipt) => read_receipt(receipt).into_iter().collect(),
        Event::MarkChatAsReadUpdate(update) => marked_read(update).into_iter().collect(),
        Event::ContactUpdate(update) => contact(update),
        Event::DeleteMessageForMeUpdate(deleted) => vec![Incoming::DeletedForMe {
            chat: id(&deleted.chat_jid),
            id: deleted.message_id.clone(),
        }],
        Event::Presence(p) => vec![Incoming::Online {
            id: id(&p.from),
            online: !p.unavailable,
        }],
        Event::PictureUpdate(p) => vec![Incoming::PictureChanged { id: id(&p.jid) }],
        Event::MuteUpdate(update) => vec![mutes::muted(update)],
        Event::PushNameUpdate(p) => vec![Incoming::OwnName {
            id: id(&p.jid),
            name: p.new_push_name.clone(),
        }],
        _ => connection(event).map(Into::into).into_iter().collect(),
    }
}

fn connection(event: &Event) -> Option<ConnectionEvent> {
    match event {
        Event::PairingQrCode(qr) => Some(ConnectionEvent::Asks(Request::Scan {
            code: qr.code.clone(),
            lasts: qr.timeout + LATER_QR_CODES,
        })),
        Event::PairingQrCodesExhausted(_) => Some(ConnectionEvent::AskedInVain),
        Event::PairSuccess(_) => Some(ConnectionEvent::Linked),
        Event::OfflineSyncCompleted(_) => Some(ConnectionEvent::UpToDate),
        Event::Disconnected(_) => Some(ConnectionEvent::Disconnected { reason: None }),
        Event::LoggedOut(_) => Some(ConnectionEvent::LoggedOut),
        _ => None,
    }
}

/// The server got something from us. It says its time, and it is the one of our messages.
fn acknowledged(ack: &ServerAck) -> Vec<Incoming> {
    let Some(now) = ack.timestamp.map(|t| t.timestamp()) else {
        return Vec::new();
    };
    let is_message = ack.class.as_deref() == Some("message") && ack.error.is_none();
    let delivered = is_message.then(|| Incoming::Delivered {
        id: ack.id.clone(),
        ts: now,
    });
    let clock = [Incoming::Clock { now }];
    clock.into_iter().chain(delivered).collect()
}

/// The user changed a contact on their phone.
fn contact(update: &ContactUpdate) -> Vec<Incoming> {
    let action = &update.action;
    let forms = action.lid_jid.as_ref().zip(action.pn_jid.as_ref());
    let forms = forms.and_then(|(lid, pn)| same_person(lid, pn));
    let name = action.full_name.as_ref().or(action.first_name.as_ref());
    let name = Incoming::ContactName {
        id: id(&update.jid),
        name: name.cloned().unwrap_or_default(),
    };
    forms.into_iter().chain([name]).collect()
}

fn read_receipt(receipt: &Receipt) -> Option<Incoming> {
    let who = match receipt.r#type {
        ReceiptType::ReadSelf => None,
        ReceiptType::Read => Some(id(&receipt.source.sender)),
        _ => return None,
    };
    let ids = receipt.message_ids.iter().cloned();
    Some(Incoming::Read {
        ids: ids.collect(),
        who,
    })
}

/// A chat was marked as read, or as unread, which says nothing here.
fn marked_read(update: &MarkChatAsReadUpdate) -> Option<Incoming> {
    if update.action.read != Some(true) {
        return None;
    }
    let range = update.action.message_range.as_option();
    let last = range.and_then(|r| r.last_message_timestamp);
    Some(Incoming::MarkedRead {
        chat: id(&update.jid),
        until: last.unwrap_or_else(|| update.timestamp.timestamp()),
    })
}

/// Load all group names and participants in one request.
async fn refresh_groups(cx: Context, client: Arc<Client>) {
    match client.groups().get_participating().await {
        Ok(groups) => cx.receive(
            groups
                .iter()
                .flat_map(|(jid, meta)| group(jid, meta))
                .collect(),
        ),
        Err(e) => log::warn!("fetching groups failed: {e}"),
    }
}

fn group(jid: &Jid, meta: &GroupMetadata) -> Vec<Incoming> {
    // Messages and contacts may know the people by number, the group by LID.
    let people = meta.participants.iter();
    let forms = people.filter_map(|p| same_person(&id(&p.jid), &id(p.phone_number.as_ref()?)));
    let group = Incoming::Group(Group {
        id: id(jid),
        name: Some(meta.subject.clone()).filter(|s| !s.is_empty()),
        members: meta.participants.iter().map(|p| id(&p.jid)).collect(),
    });
    forms.chain([group]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::storage::Folder;
    use crate::adapters::whatsapp::WhatsAppIds;
    use crate::application::login::Step;
    use crate::application::{AppState, Status, incoming};
    use crate::domain::Message;
    use whatsapp_rust::types::events::DeleteMessageForMeUpdate;
    use whatsapp_rust::types::events::PairingQrCode;
    use whatsapp_rust::types::message::MessageSource;

    const ME: &str = "34600000009@s.whatsapp.net";
    const ANA: &str = "34600000001@s.whatsapp.net";

    fn state() -> AppState {
        let mut st = AppState::default();
        st.data.ids = &WhatsAppIds;
        st
    }

    /// Nothing here has thumbnails to save.
    fn thumbnails() -> Thumbnails {
        Thumbnails(Folder::new(std::env::temp_dir().join("xat-tests")))
    }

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
        let mut st = state();
        for chat in [ANA, "120363000000000001@g.us"] {
            for id in ["a", "b"] {
                let message = Message {
                    id: id.into(),
                    text: "hello".into(),
                    ts: 1,
                    ..Default::default()
                };
                st.data.push_message(chat, message, false);
            }
            let deleted = DeleteMessageForMeUpdate::builder()
                .chat_jid(chat.parse().unwrap())
                .message_id("a".into())
                .from_me(false)
                .timestamp(chrono::DateTime::from_timestamp(1, 0).unwrap())
                .action(Box::default())
                .from_full_sync(false)
                .build();
            incoming::apply_all(
                &mut st,
                read(&Event::DeleteMessageForMeUpdate(deleted), &thumbnails()),
            );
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

    #[test]
    fn a_code_says_how_long_all_of_them_will_come() {
        let code = PairingQrCode::builder()
            .code("first".into())
            .timeout(Duration::from_secs(60))
            .build();
        let mut st = state();
        let before = chrono::Utc::now().timestamp();
        incoming::apply_all(&mut st, read(&Event::PairingQrCode(code), &thumbnails()));
        let Status::Linking(Step::Scan { code, expires_at }) = st.status else {
            panic!("the code should be on screen");
        };
        assert_eq!(code, "first");
        assert!((before + 160..before + 170).contains(&expires_at));
    }
}
