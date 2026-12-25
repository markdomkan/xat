//! WhatsApp's messages turned into ours.

mod body;
mod history;

use self::body::{content, link_of, mentions_of, quote_of};
use super::ids::{WhatsAppIds, id as id_of, same_person};
use super::media::Thumbnails;
use crate::application::incoming::{Arrival, Edit, Incoming};
use crate::domain::{Ids, Kind, Message, Reaction};
use whatsapp_rust::prelude::*;
use whatsapp_rust::types::events::{DecryptFailMode, UndecryptableMessage};
use whatsapp_rust::types::message::MessageSource;

pub use self::history::history;

/// Shown while another copy of a message that could not be decrypted arrives.
// Saved as they are, in English: `texts::shown` translates them.
const WAITING: &str = "⏳ Waiting for this message. This may take a while.";
/// Shown for messages that WhatsApp only sends to the phone, such as "view once".
const OPEN_ON_PHONE: &str = "📱 Open WhatsApp on your phone to see this message.";

/// An edit or a "deleted for everyone". `None` if the message is something else; nothing inside if
/// it only matters to the protocol.
fn change_of(message: &wa::Message, chat: &str, thumbnails: &Thumbnails) -> Option<Vec<Incoming>> {
    use wa::message::protocol_message::Type;
    let p = message.get_base_message().protocol_message.as_option()?;
    let Some(id) = p.key.as_option().and_then(|k| k.id.clone()) else {
        return Some(Vec::new());
    };
    let chat = chat.to_string();
    let change = match p.r#type {
        Some(Type::REVOKE) => Some(Incoming::Deleted { chat, id }),
        Some(Type::MESSAGE_EDIT) => p.edited_message.as_option().map(|new| {
            Incoming::Edited(Edit {
                text: new
                    .text_content()
                    .or_else(|| new.get_caption())
                    .unwrap_or_default()
                    .to_string(),
                mentions: mentions_of(new),
                // The edited text carries its own preview (or none if the link was removed).
                link: link_of(new, &format!("{id}.edit"), thumbnails),
                chat,
                id,
            })
        }),
        _ => None,
    };
    Some(change.into_iter().collect())
}

/// A reaction. `None` if the message is something else; nothing inside if it is for no message.
fn reaction_of(message: &wa::Message, info: &MessageInfo) -> Option<Vec<Incoming>> {
    let r = message.get_base_message().reaction_message.as_option()?;
    let src = &info.source;
    let id = r.key.as_option().and_then(|k| k.id.clone());
    let reacted = id.map(|id| Incoming::Reacted {
        chat: id_of(&src.chat),
        id,
        reaction: Reaction {
            sender_id: (!src.is_from_me).then(|| id_of(&src.sender)),
            emoji: r.text.clone().unwrap_or_default(),
            ts: r
                .sender_timestamp_ms
                .unwrap_or_else(|| info.timestamp.timestamp_millis()),
        },
    });
    Some(reacted.into_iter().collect())
}

/// What a message that has just arrived says.
pub fn live(message: &wa::Message, info: &MessageInfo, thumbnails: &Thumbnails) -> Vec<Incoming> {
    let chat = id_of(&info.source.chat);
    let id = info.id.clone();
    let not_shown = Incoming::NotShown {
        chat: chat.clone(),
        id: id.clone(),
    };
    if let Some(change) = change_of(message, &chat, thumbnails) {
        return change.into_iter().chain([not_shown]).collect();
    }
    if let Some(reaction) = reaction_of(message, info) {
        let mut events = contact_of(info);
        events.extend(reaction);
        events.push(not_shown);
        return events;
    }
    let Some((text, media)) = content(message, &id, thumbnails) else {
        return vec![not_shown];
    };
    let mut events = contact_of(info);
    events.push(Incoming::Message(Arrival {
        message: Message {
            media,
            mentions: mentions_of(message),
            quote: quote_of(message, &id, thumbnails),
            link: link_of(message, &id, thumbnails),
            ..message_of(info, text)
        },
        chat,
        late: info.is_offline,
    }));
    events
}

/// A message that could not be decrypted: say so in the chat instead of losing it silently.
/// The library asks for another copy, which replaces the notice.
pub fn undecryptable(event: &UndecryptableMessage) -> Vec<Incoming> {
    let info = &event.info;
    let chat = id_of(&info.source.chat);
    log::warn!("could not decrypt message {}", info.id);
    // The sender marks as hidden what is not a bubble, such as reactions.
    if event.decrypt_fail_mode == DecryptFailMode::Hide || WhatsAppIds.kind(&chat) == Kind::Hidden {
        return Vec::new();
    }
    let copy_expected = !event.unavailable_type.is_unrecoverable_fanout();
    let text = if copy_expected {
        WAITING
    } else {
        OPEN_ON_PHONE
    };
    let mut events = contact_of(info);
    events.push(Incoming::Unreadable {
        arrival: Arrival {
            chat,
            message: message_of(info, text.into()),
            late: info.is_offline,
        },
        copy_expected,
    });
    events
}

/// The name of the sender and the two forms of their jid.
fn contact_of(info: &MessageInfo) -> Vec<Incoming> {
    let src = &info.source;
    let named = !src.is_from_me && !info.push_name.is_empty();
    let name = named.then(|| Incoming::OwnName {
        id: id_of(&src.sender),
        name: info.push_name.clone(),
    });
    other_form(src).into_iter().chain(name).collect()
}

/// The LID and the phone number of a person, so their chat is not split in two.
fn other_form(src: &MessageSource) -> Option<Incoming> {
    let other = match (src.is_group, src.is_from_me) {
        (true, _) => None,
        (false, true) => src.recipient_alt.as_ref(),
        (false, false) => src.sender_alt.as_ref(),
    };
    let (chat, other) = (id_of(&src.chat), id_of(other?));
    same_person(&chat, &other).or_else(|| same_person(&other, &chat))
}

/// A received message with only its text.
fn message_of(info: &MessageInfo, text: String) -> Message {
    let src = &info.source;
    Message {
        id: info.id.clone(),
        from_me: src.is_from_me,
        sender_id: src.is_group.then(|| id_of(&src.sender)),
        sender_name: (src.is_group && !info.push_name.is_empty()).then(|| info.push_name.clone()),
        text,
        ts: info.timestamp.timestamp(),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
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
                edited_message: edited.map_or_default(Into::into),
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
}
