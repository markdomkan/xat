//! WhatsApp's messages turned into ours.

use super::media;
use crate::application::AppState;
use crate::domain::{LinkPreview, Media, Msg, Quote, is_group, is_masked_number, strip_device};
use whatsapp_rust::prelude::*;

/// Body text and media for a message, or `None` for messages that should not
/// be shown as a bubble (reactions, protocol/control messages, etc.).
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
            format!("👤 {}", m.display_name.as_deref().unwrap_or("Contact")),
            None,
        ));
    }
    None
}

/// The message a reply quotes, read from the `ContextInfo` of its body.
fn quote_of(message: &wa::Message, id: &str) -> Option<Quote> {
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
    let ctx = ctx!(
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
    )?;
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

/// Handles edits and "deleted for everyone". Returns true if the message was one.
fn apply_protocol(st: &mut AppState, chat: &str, message: &wa::Message) -> bool {
    use wa::message::protocol_message::Type;
    let Some(p) = message.get_base_message().protocol_message.as_option() else {
        return false;
    };
    let Some(target) = p.key.as_option().and_then(|k| k.id.clone()) else {
        return true;
    };
    match p.r#type {
        Some(Type::REVOKE) => st.data.apply_revoke(chat, &target),
        Some(Type::MESSAGE_EDIT) => {
            if let Some(new) = p.edited_message.as_option() {
                let text = new
                    .text_content()
                    .or_else(|| new.get_caption())
                    .unwrap_or_default()
                    .to_string();
                st.data.apply_edit(chat, &target, &text);
                // The edited text carries its own preview (or none if the link was removed).
                let link = link_of(new, &format!("{target}.edit"));
                let chat = st.data.canonical(chat);
                if let Some(m) = st.data.find_msg_mut(&chat, &target) {
                    m.link = link;
                }
            }
        }
        _ => {}
    }
    true
}

pub fn ingest_live(st: &mut AppState, message: &wa::Message, info: &MessageInfo) {
    if apply_protocol(st, &info.source.chat.to_string(), message) {
        return;
    }
    let id = info.id.to_string();
    let Some((text, media)) = content(message, &id) else {
        return;
    };
    let src = &info.source;
    let chat = src.chat.to_string();
    let sender = strip_device(&src.sender.to_string());

    // Learn LID <-> phone number pairs so DMs don't split into two chats.
    if !src.is_group {
        let alt = if src.is_from_me {
            &src.recipient_alt
        } else {
            &src.sender_alt
        };
        if let Some(alt) = alt {
            let (a, b) = (chat.clone(), alt.to_string());
            if a.ends_with("@lid") {
                st.data.add_lid_mapping(&a, &b);
            } else if b.ends_with("@lid") {
                st.data.add_lid_mapping(&b, &a);
            }
        }
    }
    if !src.is_from_me && !info.push_name.is_empty() {
        st.data.set_name(&sender, &info.push_name, false);
    }
    let msg = Msg {
        id,
        from_me: src.is_from_me,
        sender_jid: src.is_group.then(|| sender.clone()),
        sender: (src.is_group && !info.push_name.is_empty()).then(|| info.push_name.clone()),
        text,
        ts: info.timestamp.timestamp(),
        media,
        edited: false,
        deleted: false,
        quote: quote_of(message, &info.id.to_string()),
        link: link_of(message, &info.id.to_string()),
    };
    st.data.push_message(&chat, msg, true);
}

pub fn ingest_history(st: &mut AppState, sync: &wa::HistorySync) {
    for m in &sync.phone_number_to_lid_mappings {
        if let (Some(pn), Some(lid)) = (&m.pn_jid, &m.lid_jid) {
            st.data.add_lid_mapping(lid, pn);
        }
    }
    for p in &sync.pushnames {
        if let (Some(id), Some(name)) = (&p.id, &p.pushname) {
            st.data.set_name(id, name, false);
        }
    }
    for conv in &sync.conversations {
        if let (Some(lid), Some(pn)) = (&conv.lid_jid, &conv.pn_jid) {
            st.data.add_lid_mapping(lid, pn);
        }
        let chat_jid = st.data.canonical(&conv.id);
        if chat_jid.ends_with("@broadcast") || chat_jid.ends_with("@newsletter") {
            continue;
        }
        let group = is_group(&chat_jid);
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
            if apply_protocol(st, &chat_jid, inner) {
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
                ts: wmi.message_timestamp.unwrap_or(0) as i64,
                media,
                edited: false,
                deleted: false,
                quote: quote_of(inner, &key.id.clone().unwrap_or_default()),
                link: link_of(inner, &key.id.clone().unwrap_or_default()),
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
    use crate::adapters::whatsapp::client::context_info;
    use crate::application::ports::ReplyTo;
    use wa::message::protocol_message::Type;

    const ANA: &str = "34600000001@s.whatsapp.net";
    const ANA_LID: &str = "111@lid";
    const GROUP: &str = "123@g.us";

    fn info(id: &str, chat: &str, sender: &str) -> MessageInfo {
        let mut info = MessageInfo {
            id: id.into(),
            push_name: "Ana".into(),
            timestamp: chrono::DateTime::from_timestamp(1000, 0).unwrap(),
            ..Default::default()
        };
        info.source.chat = chat.parse().unwrap();
        info.source.sender = sender.parse().unwrap();
        info.source.is_group = is_group(chat);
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
        let mut st = AppState::default();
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
    fn a_direct_message_teaches_the_other_form_of_the_contact() {
        let mut st = AppState::default();
        let mut i = info("a", ANA_LID, ANA_LID);
        i.source.sender_alt = Some(ANA.parse().unwrap());
        ingest_live(&mut st, &wa::Message::text("hello"), &i);
        assert_eq!(messages(&st, ANA).len(), 1);
        assert!(messages(&st, ANA_LID).is_empty());
    }

    #[test]
    fn edits_and_revokes_change_the_original() {
        let mut st = AppState::default();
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

    #[test]
    fn messages_without_content_are_not_shown() {
        let mut st = AppState::default();
        ingest_live(&mut st, &wa::Message::default(), &info("a", ANA, ANA));
        assert!(messages(&st, ANA).is_empty());
    }

    #[test]
    fn history_brings_chats_names_and_unread_counts() {
        let mut st = AppState::default();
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
            media: None,
        };
        let message = wa::Message::text_with_context("answer", context_info(&reply));
        let quote = quote_of(&message, "b").unwrap();
        assert_eq!((quote.id.as_str(), quote.text.as_str()), ("a", "question"));
        assert_eq!(quote.sender_jid.as_deref(), Some(ANA));
    }
}
