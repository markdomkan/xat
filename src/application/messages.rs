//! Sending, editing and deleting messages. The change shows at once and is corrected if
//! WhatsApp refuses it.

use super::AppState;
use super::commands::Context;
use super::ports::{Outgoing, ReplyTo, WhatsApp, WhatsAppError};
use super::previews;
use crate::domain::{LinkPreview, Media, MediaKind, Msg, Quote, first_link, is_group};
use crate::texts::{Language, TextKey, localized_with};
use std::collections::HashMap;

pub async fn send_text(
    cx: &Context,
    whatsapp: &impl WhatsApp,
    chat: &str,
    text: &str,
    mentions: &[String],
    reply_to: Option<String>,
    preview: bool,
) {
    let (id, reply) = show_sending(cx, chat, text, mentions, None, reply_to);
    let card = match first_link(text).filter(|_| preview) {
        Some(link) => previews::wait(&cx.state, &cx.links, link).await,
        None => None,
    };
    if let Some(card) = &card {
        // Show the card on our copy right away, while the thumbnail uploads.
        if let Some(m) = cx.state.lock().unwrap().data.find_msg_mut(chat, &id) {
            m.link = Some(LinkPreview {
                url: card.matched.clone(),
                title: card.title.clone(),
                description: card.description.clone(),
                thumb: card.thumb_path.clone(),
                wide: card.wide,
            });
        }
        (cx.repaint)();
    }
    let sent = whatsapp
        .send_text(chat, text, mentions, reply.as_ref(), card.as_deref())
        .await;
    finish_send(cx, chat, &id, sent);
}

pub async fn send_file(
    cx: &Context,
    whatsapp: &impl WhatsApp,
    chat: &str,
    file: Outgoing,
    caption: String,
    mentions: &[String],
    reply_to: Option<String>,
) {
    let media = Media {
        kind: file.kind,
        mime: file.mime.clone(),
        file_name: (file.kind == MediaKind::Document).then(|| file.file_name.clone()),
        size: file.data.len() as u64,
        width: file.width,
        height: file.height,
        seconds: file.seconds,
        proto: String::new(),
        thumb: None,
        local: None,
    };
    let attached = Some((media, &file));
    let (id, reply) = show_sending(cx, chat, &caption, mentions, attached, reply_to);
    let sent = whatsapp
        .send_media(chat, &file, &caption, mentions, reply.as_ref())
        .await;
    {
        let mut st = cx.state.lock().unwrap();
        st.downloading.remove(&id);
        if let Ok(sent) = &sent
            && let Some(m) = st.data.find_msg_mut(chat, &id)
            && let Some(media) = &mut m.media
        {
            media.proto = sent.proto.clone();
        }
    }
    finish_send(cx, chat, &id, sent.map(|s| s.id));
}

/// Add our message to the chat before WhatsApp has it. Returns its temporary id and what the
/// outgoing message quotes.
fn show_sending(
    cx: &Context,
    chat: &str,
    text: &str,
    mentions: &[String],
    media: Option<(Media, &Outgoing)>,
    reply_to: Option<String>,
) -> (String, Option<ReplyTo>) {
    let nanos = chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let id = format!("local-{nanos}");
    let uploading = media.is_some();
    // Keep a local copy so the message can be shown or played immediately and later.
    let media = media.map(|(mut media, file)| {
        media.local = cx.files.save(&id, &media, &file.data).ok().or_else(|| {
            file.source
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned())
        });
        media.thumb = file
            .thumbnail
            .as_ref()
            .and_then(|jpeg| cx.files.save_thumbnail(&id, jpeg).ok());
        media
    });
    let mut st = cx.state.lock().unwrap();
    // It goes last until WhatsApp says its time, even if the clock is behind.
    let newest = st.data.newest_ts(chat);
    let ts = newest.map_or(st.now(), |newest| newest.max(st.now()));
    let (reply, quote) = reply_to.and_then(|r| reply_context(&st, chat, &r)).unzip();
    st.data.push_message(
        chat,
        Msg {
            id: id.clone(),
            from_me: true,
            sender_jid: None,
            sender: None,
            text: text.to_string(),
            mentions: mentions.to_vec(),
            ts,
            media,
            edited: false,
            deleted: false,
            waiting: false,
            quote,
            link: None,
            reactions: Vec::new(),
        },
        false,
    );
    if uploading {
        st.downloading.insert(id.clone()); // shows a spinner while uploading
    }
    drop(st);
    (cx.repaint)();
    (id, reply)
}

/// Replace the optimistic local id with the server id (or mark as failed).
fn finish_send(cx: &Context, chat: &str, local_id: &str, result: Result<String, WhatsAppError>) {
    let mut st = cx.state.lock().unwrap();
    if let Some(m) = st.data.find_msg_mut(chat, local_id) {
        match result {
            Ok(id) => {
                m.id = id.clone();
                st.claim_time(&id);
            }
            Err(e) => {
                // Saved in English: `texts::shown` translates it.
                let notice = TextKey::NotSent
                    .in_language(Language::English)
                    .replace("{}", &e.to_string());
                m.text = format!("{}\n{notice}", m.text).trim().to_string();
            }
        }
    }
    st.data.dirty = true;
}

/// What a reply to message `id` carries, and the quote to show on our copy.
fn reply_context(st: &AppState, chat: &str, id: &str) -> Option<(ReplyTo, Quote)> {
    let chat = st.data.canonical(chat);
    let original = st
        .data
        .chats
        .get(&chat)?
        .messages
        .iter()
        .rev()
        .find(|m| m.id == id)?;
    if !original.has_server_id() || original.deleted || original.waiting {
        return None;
    }
    let participant = if original.from_me {
        let me = &st.data.me;
        me.iter()
            .find(|j| j.ends_with("@s.whatsapp.net"))
            .or(me.first())
            .cloned()
    } else if is_group(&chat) {
        original.sender_jid.clone()
    } else {
        Some(chat.clone())
    };
    let media = original.media.as_ref();
    let quote = Quote {
        id: id.to_string(),
        sender_jid: participant.clone(),
        text: original.text.clone(),
        mentions: original.mentions.clone(),
        kind: media.map(|m| m.kind),
        seconds: media.map_or(0, |m| m.seconds),
        file_name: media.and_then(|m| m.file_name.clone()),
        thumb: media.and_then(|m| m.thumb.clone()),
    };
    let reply = ReplyTo {
        id: id.to_string(),
        participant,
        text: original.text.clone(),
        mentions: original.mentions.clone(),
        media: original.media.clone(),
    };
    Some((reply, quote))
}

pub async fn edit(
    cx: &Context,
    whatsapp: &impl WhatsApp,
    chat: &str,
    id: &str,
    text: &str,
    mentions: &[String],
) {
    let old = {
        let mut st = cx.state.lock().unwrap();
        let old = st
            .data
            .find_msg_mut(chat, id)
            .map(|m| (m.text.clone(), m.mentions.clone(), m.edited));
        st.data.apply_edit(chat, id, text, mentions);
        old
    };
    if let Err(e) = whatsapp.edit(chat, id, text, mentions).await {
        let mut st = cx.state.lock().unwrap();
        if let (Some(m), Some((text, mentions, edited))) = (st.data.find_msg_mut(chat, id), old) {
            m.text = text;
            m.mentions = mentions;
            m.edited = edited;
        }
        st.toast = Some(localized_with(TextKey::CouldNotEdit, e.to_string()));
    }
}

pub async fn delete_for_everyone(cx: &Context, whatsapp: &impl WhatsApp, chat: &str, id: &str) {
    match whatsapp.delete_for_everyone(chat, id).await {
        Ok(()) => cx.state.lock().unwrap().data.apply_revoke(chat, id),
        Err(e) => cx.toast(localized_with(TextKey::CouldNotDelete, e.to_string())),
    }
}

pub async fn delete_for_me(
    cx: &Context,
    whatsapp: &impl WhatsApp,
    chat: &str,
    id: &str,
    from_me: bool,
    sender: Option<&str>,
    ts: i64,
) {
    cx.state.lock().unwrap().data.remove_message(chat, id);
    if id.starts_with("local-") {
        return;
    }
    if let Err(e) = whatsapp.delete_for_me(chat, id, from_me, sender, ts).await {
        log::warn!("delete for me sync failed: {e}");
    }
}

/// Send the read receipts, grouped by sender (WhatsApp requires it in groups).
pub async fn mark_read(whatsapp: &impl WhatsApp, chat: &str, ids: Vec<(String, Option<String>)>) {
    let mut by_sender: HashMap<Option<String>, Vec<String>> = HashMap::new();
    for (id, sender) in ids {
        by_sender.entry(sender).or_default().push(id);
    }
    for (sender, ids) in by_sender {
        if let Err(e) = whatsapp.mark_read(chat, sender.as_deref(), &ids).await {
            log::warn!("mark_as_read failed: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{FakeWhatsApp, context};
    use super::*;

    const ANA: &str = "34600000001@s.whatsapp.net";
    const ME: &str = "34600000009@s.whatsapp.net";
    const GROUP: &str = "123@g.us";

    fn received(cx: &Context, chat: &str, id: &str, text: &str) {
        let message = serde_json::json!({
            "id": id, "from_me": false, "sender": null, "sender_jid": ANA, "text": text, "ts": 1
        });
        let message = serde_json::from_value(message).unwrap();
        cx.state
            .lock()
            .unwrap()
            .data
            .push_message(chat, message, true);
    }

    fn last(cx: &Context, chat: &str) -> Msg {
        cx.state.lock().unwrap().data.chats[chat]
            .messages
            .last()
            .unwrap()
            .clone()
    }

    fn photo() -> Outgoing {
        Outgoing {
            source: None,
            kind: MediaKind::Image,
            mime: "image/jpeg".into(),
            data: vec![1, 2, 3],
            file_name: "photo.jpg".into(),
            width: 10,
            height: 5,
            seconds: 0,
            thumbnail: Some(vec![1]),
            waveform: None,
        }
    }

    #[tokio::test]
    async fn a_sent_text_gets_the_id_of_whatsapp() {
        let (cx, whatsapp) = (context(), FakeWhatsApp::default());
        send_text(&cx, &whatsapp, ANA, "hello", &[], None, true).await;
        let m = last(&cx, ANA);
        assert_eq!(
            (m.id.as_str(), m.text.as_str(), m.from_me),
            ("sent-1", "hello", true)
        );
        assert_eq!(whatsapp.calls(), ["text hello"]);
    }

    #[tokio::test]
    async fn a_text_that_fails_stays_in_the_chat_with_the_reason() {
        let (cx, whatsapp) = (context(), FakeWhatsApp::offline());
        send_text(&cx, &whatsapp, ANA, "hello", &[], None, true).await;
        let m = last(&cx, ANA);
        assert!(!m.has_server_id());
        assert_eq!(m.text, "hello\n⚠ Not sent: offline");
    }

    #[tokio::test]
    async fn the_time_of_a_sent_text_does_not_depend_on_the_clock() {
        for clock_error in [360, -360] {
            let (cx, whatsapp) = (context(), FakeWhatsApp::default());
            // What this computer would call "now", if its clock were wrong.
            let real = chrono::Utc::now().timestamp() - clock_error;
            send_text(&cx, &whatsapp, ANA, "question", &[], None, true).await;
            {
                let mut st = cx.state.lock().unwrap();
                st.set_clock(real);
                st.confirm_time("sent-1", real);
            }
            assert_eq!(last(&cx, ANA).ts, real);
            // The next one is right even before it is confirmed.
            send_text(&cx, &whatsapp, ANA, "more", &[], None, true).await;
            let m = last(&cx, ANA);
            assert_eq!(m.text, "more");
            assert!((m.ts - real).abs() <= 1);
        }
    }

    #[tokio::test]
    async fn a_time_confirmed_before_the_id_is_known_is_used() {
        let (cx, whatsapp) = (context(), FakeWhatsApp::default());
        cx.state.lock().unwrap().confirm_time("sent-1", 100);
        send_text(&cx, &whatsapp, ANA, "hello", &[], None, true).await;
        assert_eq!(last(&cx, ANA).ts, 100);
    }

    #[tokio::test]
    async fn a_link_goes_out_with_its_card_unless_it_was_closed() {
        let (cx, whatsapp) = (context(), FakeWhatsApp::default());
        send_text(
            &cx,
            &whatsapp,
            ANA,
            "see https://example.com",
            &[],
            None,
            true,
        )
        .await;
        assert_eq!(last(&cx, ANA).link.unwrap().title, "Title");
        send_text(
            &cx,
            &whatsapp,
            ANA,
            "see https://example.com",
            &[],
            None,
            false,
        )
        .await;
        assert!(last(&cx, ANA).link.is_none());
        assert_eq!(
            whatsapp.calls(),
            [
                "text see https://example.com + card",
                "text see https://example.com"
            ]
        );
    }

    #[tokio::test]
    async fn a_reply_quotes_the_original_message() {
        let (cx, whatsapp) = (context(), FakeWhatsApp::default());
        received(&cx, GROUP, "q", "question");
        send_text(&cx, &whatsapp, GROUP, "answer", &[], Some("q".into()), true).await;
        let quote = last(&cx, GROUP).quote.unwrap();
        assert_eq!((quote.id.as_str(), quote.text.as_str()), ("q", "question"));
        assert_eq!(whatsapp.calls(), [format!("text answer > q of {ANA}")]);
    }

    #[tokio::test]
    async fn our_own_messages_are_quoted_with_our_number() {
        let (cx, whatsapp) = (context(), FakeWhatsApp::default());
        cx.state.lock().unwrap().data.me = vec!["9@lid".into(), ME.into()];
        send_text(&cx, &whatsapp, ANA, "one", &[], None, true).await;
        send_text(&cx, &whatsapp, ANA, "two", &[], Some("sent-1".into()), true).await;
        assert_eq!(whatsapp.calls()[1], format!("text two > sent-1 of {ME}"));
    }

    #[test]
    fn messages_not_sent_yet_or_deleted_cannot_be_quoted() {
        let cx = context();
        received(&cx, ANA, "local-1", "x");
        received(&cx, ANA, "b", "y");
        let mut st = cx.state.lock().unwrap();
        st.data.apply_revoke(ANA, "b");
        assert!(reply_context(&st, ANA, "local-1").is_none());
        assert!(reply_context(&st, ANA, "b").is_none());
        assert!(reply_context(&st, ANA, "unknown").is_none());
    }

    #[tokio::test]
    async fn a_sent_photo_keeps_a_local_copy() {
        let (cx, whatsapp) = (context(), FakeWhatsApp::default());
        send_file(&cx, &whatsapp, ANA, photo(), "caption".into(), &[], None).await;
        let m = last(&cx, ANA);
        let media = m.media.unwrap();
        assert_eq!((m.id.as_str(), m.text.as_str()), ("sent-1", "caption"));
        assert_eq!(media.proto, "proto");
        assert!(media.local.is_some() && media.thumb.is_some());
        assert!(cx.state.lock().unwrap().downloading.is_empty());
    }

    #[tokio::test]
    async fn an_edit_that_fails_is_undone() {
        let cx = context();
        received(&cx, ANA, "a", "old");
        edit(&cx, &FakeWhatsApp::offline(), ANA, "a", "new", &[]).await;
        let m = last(&cx, ANA);
        assert_eq!((m.text.as_str(), m.edited), ("old", false));
        assert!(cx.state.lock().unwrap().toast.is_some());

        edit(&cx, &FakeWhatsApp::default(), ANA, "a", "new", &[]).await;
        let m = last(&cx, ANA);
        assert_eq!((m.text.as_str(), m.edited), ("new", true));
    }

    #[tokio::test]
    async fn a_message_is_deleted_for_everyone_only_if_whatsapp_agrees() {
        let cx = context();
        received(&cx, ANA, "a", "text");
        delete_for_everyone(&cx, &FakeWhatsApp::offline(), ANA, "a").await;
        assert!(!last(&cx, ANA).deleted);
        delete_for_everyone(&cx, &FakeWhatsApp::default(), ANA, "a").await;
        assert!(last(&cx, ANA).deleted);
    }

    #[tokio::test]
    async fn read_receipts_are_grouped_by_sender() {
        let whatsapp = FakeWhatsApp::default();
        let from = |id: &str, who: &str| (id.to_string(), Some(who.to_string()));
        let ids = vec![from("1", "ana"), from("2", "pol"), from("3", "ana")];
        mark_read(&whatsapp, GROUP, ids).await;
        let mut calls = whatsapp.calls();
        calls.sort();
        assert_eq!(calls, ["read ana 1,3", "read pol 2"]);
    }
}
