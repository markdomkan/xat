use super::*;
use crate::adapters::storage::Folder;
use crate::adapters::whatsapp::WhatsAppIds;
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
            .action(Default::default())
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
    let Status::Qr { code, expires_at } = st.status else {
        panic!("the code should be on screen");
    };
    assert_eq!(code, "first");
    assert!((before + 160..before + 170).contains(&expires_at));
}
