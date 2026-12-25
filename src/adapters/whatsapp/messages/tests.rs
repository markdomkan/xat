use super::*;
use crate::adapters::storage::Folder;
use crate::adapters::whatsapp::client::{context_info, outgoing_context};
use crate::application::ports::ReplyTo;
use crate::application::{AppState, incoming};
use crate::domain::Chats;
use wa::message::protocol_message::Type;
use whatsapp_rust::types::events::UnavailableType;

const ANA: &str = "34600000001@s.whatsapp.net";
const ANA_LID: &str = "111@lid";
const GROUP: &str = "123@g.us";

fn state() -> AppState {
    AppState {
        data: Chats {
            ids: &WhatsAppIds,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// None of these messages has thumbnails to save.
fn thumbnails() -> Thumbnails {
    Thumbnails(Folder::new(std::env::temp_dir().join("xat-tests")))
}

fn ingest_live(st: &mut AppState, message: &wa::Message, info: &MessageInfo) {
    incoming::apply_all(st, live(message, info, &thumbnails()));
}

fn ingest_undecryptable(st: &mut AppState, failed: &UndecryptableMessage) {
    incoming::apply_all(st, super::undecryptable(failed));
}

fn info(id: &str, chat: &str, sender: &str) -> MessageInfo {
    let mut info = MessageInfo {
        id: id.into(),
        push_name: "Ana".into(),
        timestamp: chrono::DateTime::from_timestamp(1000, 0).unwrap(),
        ..Default::default()
    };
    info.source.chat = chat.parse().unwrap();
    info.source.sender = sender.parse().unwrap();
    info.source.is_group = WhatsAppIds.kind(chat) == Kind::Group;
    info
}

fn protocol(kind: Type, target: &str, edited: Option<wa::Message>) -> wa::Message {
    wa::Message {
        protocol_message: wa::message::ProtocolMessage {
            key: wa::MessageKey {
                id: Some(target.into()),
                ..Default::default()
            }
            .into(),
            r#type: Some(kind),
            edited_message: edited.map(Into::into).unwrap_or_default(),
            ..Default::default()
        }
        .into(),
        ..Default::default()
    }
}

fn messages<'a>(st: &'a AppState, chat: &str) -> &'a [Message] {
    st.data.chats.get(chat).map_or(&[], |c| &c.messages)
}

#[test]
fn a_received_text_is_stored_with_its_sender() {
    let mut st = state();
    let from = "34600000001:4@s.whatsapp.net";
    ingest_live(
        &mut st,
        &wa::Message::text("hello"),
        &info("a", GROUP, from),
    );
    let m = &messages(&st, GROUP)[0];
    assert_eq!((m.text.as_str(), m.ts, m.from_me), ("hello", 1000, false));
    assert_eq!(m.sender_id.as_deref(), Some(ANA));
    assert_eq!(st.data.chats[GROUP].unread, 1);
    assert_eq!(st.data.display_name(ANA), "Ana");
}

#[test]
fn only_new_messages_are_notified() {
    let mut st = state();
    let recent = |id: &str| {
        let mut info = info(id, ANA, ANA);
        info.timestamp = chrono::Utc::now();
        info
    };
    let hello = wa::Message::text("hello");
    ingest_live(&mut st, &hello, &recent("a"));
    ingest_live(&mut st, &hello, &recent("a"));
    let edit = protocol(Type::MESSAGE_EDIT, "a", Some(wa::Message::text("bye")));
    ingest_live(&mut st, &edit, &recent("b"));
    // The notice says nothing; its copy does.
    let failed = undecryptable(recent("c"), DecryptFailMode::Show);
    ingest_undecryptable(&mut st, &failed);
    let shown = |st: &AppState| -> Vec<String> {
        let show = &st.notifications.show;
        show.iter().map(|n| n.id.clone()).collect()
    };
    assert_eq!(shown(&st), ["a"]);
    ingest_live(&mut st, &hello, &recent("c"));
    assert_eq!(shown(&st), ["a", "c"]);
    // From when Xat was not connected.
    let mut old = info("d", ANA, ANA);
    old.is_offline = true;
    ingest_live(&mut st, &hello, &old);
    assert_eq!(shown(&st), ["a", "c"]);
}

#[test]
fn a_direct_message_teaches_the_other_form_of_the_contact() {
    let mut st = state();
    let mut i = info("a", ANA_LID, ANA_LID);
    i.source.sender_alt = Some(ANA.parse().unwrap());
    ingest_live(&mut st, &wa::Message::text("hello"), &i);
    assert_eq!(messages(&st, ANA).len(), 1);
    assert!(messages(&st, ANA_LID).is_empty());
}

#[test]
fn edits_and_revokes_change_the_original() {
    let mut st = state();
    ingest_live(&mut st, &wa::Message::text("helo"), &info("a", ANA, ANA));
    let edit = protocol(Type::MESSAGE_EDIT, "a", Some(wa::Message::text("hello")));
    ingest_live(&mut st, &edit, &info("b", ANA, ANA));
    assert_eq!(messages(&st, ANA).len(), 1);
    assert!(messages(&st, ANA)[0].edited);
    assert_eq!(messages(&st, ANA)[0].text, "hello");

    ingest_live(
        &mut st,
        &protocol(Type::REVOKE, "a", None),
        &info("c", ANA, ANA),
    );
    assert!(messages(&st, ANA)[0].deleted);
}

fn reaction(target: &str, emoji: &str, ms: i64) -> wa::Message {
    wa::Message {
        reaction_message: wa::message::ReactionMessage {
            key: wa::MessageKey {
                id: Some(target.into()),
                ..Default::default()
            }
            .into(),
            text: Some(emoji.into()),
            sender_timestamp_ms: Some(ms),
            ..Default::default()
        }
        .into(),
        ..Default::default()
    }
}

#[test]
fn a_received_reaction_goes_to_its_message() {
    let mut st = state();
    ingest_live(&mut st, &wa::Message::text("hi"), &info("a", GROUP, ANA));
    let from = "34600000002:3@s.whatsapp.net";
    ingest_live(&mut st, &reaction("a", "👍", 5), &info("b", GROUP, from));
    let mut mine = info("c", GROUP, "34600000009@s.whatsapp.net");
    mine.source.is_from_me = true;
    ingest_live(&mut st, &reaction("a", "😂", 6), &mine);

    assert_eq!(messages(&st, GROUP).len(), 1);
    assert_eq!(st.data.chats[GROUP].unread, 1);
    let got: Vec<_> = messages(&st, GROUP)[0]
        .reactions
        .iter()
        .map(|r| (r.sender_id.as_deref(), r.emoji.as_str()))
        .collect();
    let pol = Some("34600000002@s.whatsapp.net");
    assert_eq!(got, [(pol, "👍"), (None, "😂")]);

    ingest_live(&mut st, &reaction("a", "", 7), &info("d", GROUP, from));
    let removed = &messages(&st, GROUP)[0].reactions[1];
    assert_eq!((removed.sender_id.as_deref(), &*removed.emoji), (pol, ""));
}

#[test]
fn history_messages_bring_their_reactions() {
    let from = |from_me: bool, participant: Option<&str>| wa::Reaction {
        key: wa::MessageKey {
            from_me: Some(from_me),
            participant: participant.map(Into::into),
            ..Default::default()
        }
        .into(),
        text: Some("👍".into()),
        ..Default::default()
    };
    let senders = |reactions, chat| {
        let message = wa::WebMessageInfo {
            reactions,
            ..Default::default()
        };
        let all = history::reactions(&message, chat, WhatsAppIds.kind(chat) == Kind::Group);
        all.into_iter().map(|r| r.sender_id).collect::<Vec<_>>()
    };
    let direct = senders(vec![from(true, None), from(false, None)], ANA);
    assert_eq!(direct, [None, Some(ANA.to_string())]);
    // In a group, a reaction without its author is of no use.
    let device = Some("34600000001:4@s.whatsapp.net");
    let group = senders(vec![from(false, device), from(false, None)], GROUP);
    assert_eq!(group, [Some(ANA.to_string())]);
}

#[test]
fn messages_without_content_are_not_shown() {
    let mut st = state();
    ingest_live(&mut st, &wa::Message::default(), &info("a", ANA, ANA));
    assert!(messages(&st, ANA).is_empty());
}

fn undecryptable(info: MessageInfo, mode: DecryptFailMode) -> UndecryptableMessage {
    UndecryptableMessage::builder()
        .info(std::sync::Arc::new(info))
        .is_unavailable(false)
        .unavailable_type(UnavailableType::Unknown)
        .decrypt_fail_mode(mode)
        .build()
}

#[test]
fn an_undecryptable_message_shows_a_notice_until_its_copy_arrives() {
    let mut st = state();
    let failed = undecryptable(info("a", ANA, ANA), DecryptFailMode::Show);
    ingest_undecryptable(&mut st, &failed);
    let m = &messages(&st, ANA)[0];
    assert_eq!((m.text.as_str(), m.waiting), (WAITING, true));
    assert_eq!(st.data.chats[ANA].unread, 1);

    ingest_live(&mut st, &wa::Message::text("hello"), &info("a", ANA, ANA));
    assert_eq!(st.notifications.show.len(), 0, "it is from long ago");
    // A late failure of the same message changes nothing.
    ingest_undecryptable(&mut st, &failed);
    assert_eq!(messages(&st, ANA).len(), 1);
    let m = &messages(&st, ANA)[0];
    assert_eq!((m.text.as_str(), m.waiting), ("hello", false));
    assert_eq!(st.data.chats[ANA].unread, 1);
}

#[test]
fn a_copy_that_arrives_after_opening_the_chat_is_unread() {
    let mut st = state();
    let failed = undecryptable(info("a", ANA, ANA), DecryptFailMode::Show);
    ingest_undecryptable(&mut st, &failed);
    st.data.chat_mut(ANA).unread = 0;
    ingest_live(&mut st, &wa::Message::text("hello"), &info("a", ANA, ANA));
    assert_eq!(st.data.chats[ANA].unread, 1);
}

#[test]
fn the_notice_goes_away_if_the_copy_has_nothing_to_show() {
    let mut st = state();
    let failed = undecryptable(info("a", ANA, ANA), DecryptFailMode::Show);
    ingest_undecryptable(&mut st, &failed);
    ingest_live(&mut st, &wa::Message::default(), &info("a", ANA, ANA));
    assert!(messages(&st, ANA).is_empty());
    assert_eq!(st.data.chats[ANA].unread, 0);
}

#[test]
fn hidden_failures_and_statuses_show_no_notice() {
    let mut st = state();
    let hidden = undecryptable(info("a", ANA, ANA), DecryptFailMode::Hide);
    ingest_undecryptable(&mut st, &hidden);
    let status = info("b", "status@broadcast", ANA);
    ingest_undecryptable(&mut st, &undecryptable(status, DecryptFailMode::Show));
    assert!(st.data.chats.is_empty());
}

#[test]
fn history_brings_chats_names_and_unread_counts() {
    let mut st = state();
    let message = |id: &str, ts: u64| wa::HistorySyncMsg {
        message: wa::WebMessageInfo {
            key: wa::MessageKey {
                id: Some(id.into()),
                ..Default::default()
            }
            .into(),
            message: wa::Message::text(id).into(),
            message_timestamp: Some(ts),
            push_name: Some("Ana".into()),
            ..Default::default()
        }
        .into(),
        ..Default::default()
    };
    let chat = |id: &str| wa::Conversation {
        id: id.into(),
        messages: vec![message("b", 20), message("a", 10)],
        unread_count: Some(2),
        conversation_timestamp: Some(20),
        ..Default::default()
    };
    let sync = wa::HistorySync {
        conversations: vec![chat(ANA), chat("status@broadcast")],
        ..Default::default()
    };
    incoming::apply_all(&mut st, history(&sync, &thumbnails()));
    let ids: Vec<_> = messages(&st, ANA).iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, ["a", "b"]);
    assert_eq!(
        (st.data.chats[ANA].unread, st.data.chats[ANA].last_ts),
        (2, 20)
    );
    assert_eq!(st.data.display_name(ANA), "Ana");
    assert_eq!(st.data.chats.len(), 1);
}

#[test]
fn our_own_reply_is_read_back_as_a_quote() {
    let reply = ReplyTo {
        id: "a".into(),
        sender: Some(ANA.into()),
        text: "question".into(),
        mentions: Vec::new(),
        media: None,
    };
    let message = wa::Message::text_with_context("answer", context_info(&reply));
    let quote = quote_of(&message, "b", &thumbnails()).unwrap();
    assert_eq!((quote.id.as_str(), quote.text.as_str()), ("a", "question"));
    assert_eq!(quote.sender_id.as_deref(), Some(ANA));
}

#[test]
fn mentions_go_out_and_come_back() {
    let jids = vec![ANA_LID.to_string()];
    let context = outgoing_context(None, &jids).unwrap();
    let message = wa::Message::text_with_context("hi @111", context);
    assert_eq!(mentions_of(&message), jids);
    assert!(mentions_of(&wa::Message::text("hi")).is_empty());
    assert!(outgoing_context(None, &[]).is_none());
}
