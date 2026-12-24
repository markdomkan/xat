//! WhatsApp's messages turned into ours.

use super::ids::{WhatsAppIds, id as id_of, learn_lid, same_person, strip_device};
use super::media;
use crate::application::AppState;
use crate::application::incoming::{self, Incoming};
use crate::domain::{Ids, Kind, LinkPreview, Media, Msg, Quote, Reaction, is_masked_number};
use crate::texts::{TextKey, localized};
use whatsapp_rust::prelude::*;
use whatsapp_rust::types::events::{DecryptFailMode, UndecryptableMessage};

/// Shown while another copy of a message that could not be decrypted arrives.
// Saved as they are, in English: `texts::shown` translates them.
const WAITING: &str = "⏳ Waiting for this message. This may take a while.";
/// Shown for messages that WhatsApp only sends to the phone, such as "view once".
const OPEN_ON_PHONE: &str = "📱 Open WhatsApp on your phone to see this message.";

/// Body text and media for a message, or `None` for messages that should not
/// be shown as a bubble (protocol/control messages, etc.).
fn content(message: &wa::Message, id: &str) -> Option<(String, Option<Media>)> {
    if let Some((media, caption)) = media::extract(message, id) {
        return Some((caption, Some(media)));
    }
    if let Some(t) = message.text_content() {
        return Some((t.to_string(), None));
    }
    let base = message.get_base_message();
    if base.location_message.is_set() || base.live_location_message.is_set() {
        return Some(("📍 Location".into(), None));
    }
    if let Some(m) = base.contact_message.as_option() {
        return Some((
            format!(
                "👤 {}",
                m.display_name
                    .clone()
                    .unwrap_or_else(|| localized(TextKey::Contact))
            ),
            None,
        ));
    }
    None
}

/// What goes beside the body of a message: what it answers and who it mentions.
fn context_of(message: &wa::Message) -> Option<&wa::ContextInfo> {
    let base = message.get_base_message();
    macro_rules! ctx {
        ($($field:ident),+) => {{
            let mut found: Option<&wa::ContextInfo> = None;
            $(
                if found.is_none()
                    && let Some(m) = base.$field.as_option()
                    && let Some(c) = m.context_info.as_option()
                {
                    found = Some(c);
                }
            )+
            found
        }};
    }
    ctx!(
        extended_text_message,
        image_message,
        video_message,
        ptv_message,
        audio_message,
        document_message,
        sticker_message,
        location_message,
        live_location_message,
        contact_message,
        contacts_array_message
    )
}

fn mentions_of(message: &wa::Message) -> Vec<String> {
    let jids = context_of(message).map(|c| c.mentioned_jid.as_slice());
    jids.unwrap_or_default()
        .iter()
        .map(|j| strip_device(j))
        .collect()
}

/// The message a reply quotes.
fn quote_of(message: &wa::Message, id: &str) -> Option<Quote> {
    let ctx = context_of(message)?;
    let quoted_id = ctx.stanza_id.clone().filter(|s| !s.is_empty())?;
    let quoted = ctx.quoted_message.as_option()?;
    // Thumbnails of quoted media are saved under the reply's id.
    let (text, media) = content(quoted, &format!("{id}.quote")).unwrap_or_default();
    Some(Quote {
        id: quoted_id,
        sender_jid: ctx
            .participant
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(strip_device),
        text,
        mentions: mentions_of(quoted),
        kind: media.as_ref().map(|m| m.kind),
        seconds: media.as_ref().map_or(0, |m| m.seconds),
        file_name: media.as_ref().and_then(|m| m.file_name.clone()),
        thumb: media.and_then(|m| m.thumb),
    })
}

/// The link preview card the sender attached to a text message, if any.
fn link_of(message: &wa::Message, id: &str) -> Option<LinkPreview> {
    let m = message
        .get_base_message()
        .extended_text_message
        .as_option()?;
    let clean = |s: &Option<String>| s.as_deref().unwrap_or_default().trim().to_string();
    let url = clean(&m.matched_text);
    let (title, description) = (clean(&m.title), clean(&m.description));
    // A bare link with nothing to show (the sender's app had no preview).
    if url.is_empty() || (title.is_empty() && description.is_empty()) {
        return None;
    }
    let thumb = media::write_thumb(&format!("{id}.link"), &m.jpeg_thumbnail, "jpg");
    let wide = thumb
        .as_ref()
        .and_then(|p| image::image_dimensions(p).ok())
        .is_some_and(|(w, h)| w * 10 >= h * 13);
    Some(LinkPreview {
        url,
        title,
        description,
        thumb,
        wide,
    })
}

/// An edit or a "deleted for everyone". `None` if the message is something else; `Some(None)` if
/// it only matters to the protocol.
fn change_of(message: &wa::Message, chat: &str) -> Option<Option<Incoming>> {
    use wa::message::protocol_message::Type;
    let p = message.get_base_message().protocol_message.as_option()?;
    let Some(id) = p.key.as_option().and_then(|k| k.id.clone()) else {
        return Some(None);
    };
    let chat = chat.to_string();
    Some(match p.r#type {
        Some(Type::REVOKE) => Some(Incoming::Deleted { chat, id }),
        Some(Type::MESSAGE_EDIT) => p.edited_message.as_option().map(|new| Incoming::Edited {
            text: new
                .text_content()
                .or_else(|| new.get_caption())
                .unwrap_or_default()
                .to_string(),
            mentions: mentions_of(new),
            // The edited text carries its own preview (or none if the link was removed).
            link: link_of(new, &format!("{id}.edit")),
            chat,
            id,
        }),
        _ => None,
    })
}

/// A reaction. `None` if the message is something else; `Some(None)` if it is for no message.
fn reaction_of(message: &wa::Message, info: &MessageInfo) -> Option<Option<Incoming>> {
    let r = message.get_base_message().reaction_message.as_option()?;
    let src = &info.source;
    Some(r.key.as_option().and_then(|k| k.id.clone()).map(|id| {
        Incoming::Reacted {
            chat: id_of(&src.chat),
            id,
            reaction: Reaction {
                sender_jid: (!src.is_from_me).then(|| id_of(&src.sender)),
                emoji: r.text.clone().unwrap_or_default(),
                ts: r
                    .sender_timestamp_ms
                    .unwrap_or_else(|| info.timestamp.timestamp_millis()),
            },
        }
    }))
}

/// The reactions that come inside a message of the history. Their key is the one of the
/// reaction, so it says who reacted.
fn history_reactions(message: &wa::WebMessageInfo, chat: &str, group: bool) -> Vec<Reaction> {
    let read = |r: &wa::Reaction| {
        let key = r.key.as_option()?;
        let sender = match key.from_me {
            Some(true) => None,
            _ if group => Some(key.participant.clone()?),
            _ => Some(chat.to_string()),
        };
        Some(Reaction {
            sender_jid: sender.map(|s| strip_device(&s)),
            emoji: r.text.clone().unwrap_or_default(),
            ts: r.sender_timestamp_ms.unwrap_or(0),
        })
    };
    message.reactions.iter().filter_map(read).collect()
}

/// What a message that has just arrived says.
pub fn live(message: &wa::Message, info: &MessageInfo) -> Vec<Incoming> {
    let chat = id_of(&info.source.chat);
    let id = info.id.to_string();
    let not_shown = Incoming::NotShown {
        chat: chat.clone(),
        id: id.clone(),
    };
    if let Some(change) = change_of(message, &chat) {
        return change.into_iter().chain([not_shown]).collect();
    }
    if let Some(reaction) = reaction_of(message, info) {
        let mut events = contact_of(info);
        events.extend(reaction);
        events.push(not_shown);
        return events;
    }
    let Some((text, media)) = content(message, &id) else {
        return vec![not_shown];
    };
    let mut events = contact_of(info);
    events.push(Incoming::Message {
        msg: Msg {
            media,
            mentions: mentions_of(message),
            quote: quote_of(message, &id),
            link: link_of(message, &id),
            ..message_of(info, text)
        },
        chat,
        late: info.is_offline,
    });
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
        chat,
        msg: message_of(info, text.into()),
        late: info.is_offline,
        copy_expected,
    });
    events
}

/// The name of the sender and the two forms of their jid.
fn contact_of(info: &MessageInfo) -> Vec<Incoming> {
    let src = &info.source;
    let mut events = Vec::new();
    // Learn LID <-> phone number pairs so DMs don't split into two chats.
    if !src.is_group {
        let alt = if src.is_from_me {
            &src.recipient_alt
        } else {
            &src.sender_alt
        };
        if let Some(alt) = alt {
            let (a, b) = (id_of(&src.chat), id_of(alt));
            events.extend(same_person(&a, &b).or_else(|| same_person(&b, &a)));
        }
    }
    if !src.is_from_me && !info.push_name.is_empty() {
        events.push(Incoming::OwnName {
            id: id_of(&src.sender),
            name: info.push_name.clone(),
        });
    }
    events
}

/// A received message with only its text.
fn message_of(info: &MessageInfo, text: String) -> Msg {
    let src = &info.source;
    Msg {
        id: info.id.to_string(),
        from_me: src.is_from_me,
        sender_jid: src.is_group.then(|| id_of(&src.sender)),
        sender: (src.is_group && !info.push_name.is_empty()).then(|| info.push_name.clone()),
        text,
        mentions: Vec::new(),
        ts: info.timestamp.timestamp(),
        media: None,
        edited: false,
        deleted: false,
        waiting: false,
        quote: None,
        link: None,
        reactions: Vec::new(),
    }
}

pub fn ingest_history(st: &mut AppState, sync: &wa::HistorySync) {
    for m in &sync.phone_number_to_lid_mappings {
        if let (Some(pn), Some(lid)) = (&m.pn_jid, &m.lid_jid) {
            learn_lid(&mut st.data, lid, pn);
        }
    }
    for p in &sync.pushnames {
        if let (Some(id), Some(name)) = (&p.id, &p.pushname) {
            st.data.set_name(&strip_device(id), name, false);
        }
    }
    for conv in &sync.conversations {
        if let (Some(lid), Some(pn)) = (&conv.lid_jid, &conv.pn_jid) {
            learn_lid(&mut st.data, lid, pn);
        }
        let chat_jid = st.data.canonical(&strip_device(&conv.id));
        if st.data.ids.kind(&chat_jid) == Kind::Hidden {
            continue;
        }
        let group = st.data.is_group(&chat_jid);
        for hm in &conv.messages {
            let Some(wmi) = hm.message.as_option() else {
                continue;
            };
            let Some(key) = wmi.key.as_option() else {
                continue;
            };
            let Some(inner) = wmi.message.as_option() else {
                continue;
            };
            if let Some(change) = change_of(inner, &chat_jid) {
                if let Some(change) = change {
                    incoming::apply(st, change);
                }
                continue;
            }
            let id = key.id.clone().unwrap_or_default();
            let Some((text, media)) = content(inner, &id) else {
                continue;
            };
            let from_me = key.from_me.unwrap_or(false);
            let sender_jid = if group {
                key.participant
                    .clone()
                    .or_else(|| wmi.participant.clone())
                    .map(|s| strip_device(&s))
            } else {
                None
            };
            if let (Some(s), Some(n)) = (&sender_jid, &wmi.push_name) {
                st.data.set_name(s, n, false);
            } else if !group
                && !from_me
                && let Some(n) = &wmi.push_name
            {
                // In 1:1 chats the sender is the chat itself.
                st.data.set_name(&chat_jid, n, false);
            }
            let msg = Msg {
                id,
                from_me,
                sender_jid,
                sender: if group { wmi.push_name.clone() } else { None },
                text,
                mentions: mentions_of(inner),
                ts: wmi.message_timestamp.unwrap_or(0) as i64,
                media,
                edited: false,
                deleted: false,
                waiting: false,
                quote: quote_of(inner, &key.id.clone().unwrap_or_default()),
                link: link_of(inner, &key.id.clone().unwrap_or_default()),
                reactions: history_reactions(wmi, &chat_jid, group),
            };
            st.data.push_message(&chat_jid, msg, false);
        }
        let ts = conv
            .conversation_timestamp
            .or(conv.last_msg_timestamp)
            .unwrap_or(0) as i64;
        let chat = st.data.chat_mut(&chat_jid);
        chat.last_ts = chat.last_ts.max(ts);
        chat.unread = conv.unread_count.unwrap_or(chat.unread);
        if let Some(name) = conv.name.as_ref().or(conv.display_name.as_ref())
            && !name.is_empty()
            && !is_masked_number(name)
        {
            chat.name = Some(name.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::whatsapp::client::{context_info, outgoing_context};
    use crate::application::fakes::state;
    use crate::application::ports::ReplyTo;
    use wa::message::protocol_message::Type;
    use whatsapp_rust::types::events::UnavailableType;

    const ANA: &str = "34600000001@s.whatsapp.net";
    const ANA_LID: &str = "111@lid";
    const GROUP: &str = "123@g.us";

    fn ingest_live(st: &mut AppState, message: &wa::Message, info: &MessageInfo) {
        for event in live(message, info) {
            incoming::apply(st, event);
        }
    }

    fn ingest_undecryptable(st: &mut AppState, failed: &UndecryptableMessage) {
        for event in super::undecryptable(failed) {
            incoming::apply(st, event);
        }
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

    fn messages<'a>(st: &'a AppState, chat: &str) -> &'a [Msg] {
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
        assert_eq!(m.sender_jid.as_deref(), Some(ANA));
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
            .map(|r| (r.sender_jid.as_deref(), r.emoji.as_str()))
            .collect();
        let pol = Some("34600000002@s.whatsapp.net");
        assert_eq!(got, [(pol, "👍"), (None, "😂")]);

        ingest_live(&mut st, &reaction("a", "", 7), &info("d", GROUP, from));
        let removed = &messages(&st, GROUP)[0].reactions[1];
        assert_eq!((removed.sender_jid.as_deref(), &*removed.emoji), (pol, ""));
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
            let all = history_reactions(&message, chat, WhatsAppIds.kind(chat) == Kind::Group);
            all.into_iter().map(|r| r.sender_jid).collect::<Vec<_>>()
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
        ingest_history(&mut st, &sync);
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
            participant: Some(ANA.into()),
            text: "question".into(),
            mentions: Vec::new(),
            media: None,
        };
        let message = wa::Message::text_with_context("answer", context_info(&reply));
        let quote = quote_of(&message, "b").unwrap();
        assert_eq!((quote.id.as_str(), quote.text.as_str()), ("a", "question"));
        assert_eq!(quote.sender_jid.as_deref(), Some(ANA));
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
