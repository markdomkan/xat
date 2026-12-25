//! Sending, editing and deleting messages. The change shows at once and is corrected if the
//! channel refuses it.

use super::AppState;
use super::commands::{Context, Draft};
use super::ports::{
    Attachments, Channel, ChannelError, Deletions, Edits, FileError, MediaFiles, MessageRef,
    OutgoingFile, OutgoingText, ReplyTo,
};
use super::{media, previews};
use crate::domain::{Media, Message, Quote, Recording, first_link};
use crate::texts::{TextKey, localized_with, not_sent_notice};
use std::path::PathBuf;

pub async fn send_text(cx: &Context, channel: &dyn Channel, draft: &Draft, preview: bool) {
    let (id, reply) = show_sending(cx, draft, None);
    let card = match first_link(&draft.text).filter(|_| preview) {
        Some(link) => previews::wait(cx, link).await,
        None => None,
    };
    if let Some(card) = &card {
        // Show the card on our copy right away, while the thumbnail uploads.
        if let Some(m) = cx.state().data.message_mut(&draft.chat, &id) {
            m.link = Some(card.preview.clone());
        }
        (cx.repaint)();
    }
    let text = outgoing(draft, reply.as_ref());
    let sent = channel.send_text(&text, card.as_deref()).await;
    finish_send(cx, &draft.chat, &id, sent);
}

pub async fn send_from_disk(
    cx: &Context,
    attachments: &dyn Attachments,
    path: PathBuf,
    caption: &Draft,
) {
    match in_background(cx, move |files| files.prepare(&path)).await {
        Ok(file) => send_file(cx, attachments, &file, caption).await,
        Err(e) => cx.toast(localized_with(TextKey::CouldNotReadFile, e.to_string())),
    }
}

pub async fn send_voice(
    cx: &Context,
    attachments: &dyn Attachments,
    recording: Recording,
    caption: &Draft,
) {
    match in_background(cx, move |files| files.encode_voice(&recording)).await {
        Ok(file) => send_file(cx, attachments, &file, caption).await,
        Err(e) => cx.toast(localized_with(TextKey::CouldNotEncodeAudio, e.to_string())),
    }
}

/// Work with files takes a while, and must not hold the rest back.
async fn in_background(
    cx: &Context,
    work: impl FnOnce(&dyn MediaFiles) -> Result<OutgoingFile, FileError> + Send + 'static,
) -> Result<OutgoingFile, FileError> {
    let files = cx.tools.files.clone();
    let done = tokio::task::spawn_blocking(move || work(files.as_ref())).await;
    done.unwrap_or_else(|e| Err(FileError(e.to_string())))
}

pub async fn send_file(
    cx: &Context,
    attachments: &dyn Attachments,
    file: &OutgoingFile,
    caption: &Draft,
) {
    let (id, reply) = show_sending(cx, caption, Some(file));
    let text = outgoing(caption, reply.as_ref());
    let sent = attachments.send_media(file, &text).await;
    {
        let mut st = cx.state();
        st.transfers.finish(&id);
        if let Ok(sent) = &sent {
            media::set_source(&mut st, &caption.chat, &id, &sent.source);
        }
    }
    finish_send(cx, &caption.chat, &id, sent.map(|s| s.id));
}

fn outgoing<'a>(draft: &'a Draft, reply_to: Option<&'a ReplyTo>) -> OutgoingText<'a> {
    OutgoingText {
        chat: &draft.chat,
        text: &draft.text,
        mentions: &draft.mentions,
        reply_to,
    }
}

/// Add our message to the chat before the channel has it. Returns its temporary id and what the
/// outgoing message quotes.
fn show_sending(
    cx: &Context,
    draft: &Draft,
    file: Option<&OutgoingFile>,
) -> (String, Option<ReplyTo>) {
    let unique = chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let id = Message::temporary_id(unique);
    let media = file.map(|file| keep_copy(cx, &id, file));
    let mut st = cx.state();
    // It goes last until the channel says its time, even if the clock is behind.
    let newest = st.data.newest_ts(&draft.chat);
    let ts = newest.map_or(st.now(), |newest| newest.max(st.now()));
    let (reply, quote) = draft
        .reply_to
        .as_deref()
        .and_then(|original| reply_context(&st, &draft.chat, original))
        .unzip();
    if media.is_some() {
        st.transfers.start(&id); // shows a spinner while uploading
    }
    let message = Message {
        id: id.clone(),
        from_me: true,
        text: draft.text.clone(),
        mentions: draft.mentions.clone(),
        ts,
        media,
        quote,
        ..Default::default()
    };
    st.data.push_message(&draft.chat, message, false);
    drop(st);
    (cx.repaint)();
    (id, reply)
}

/// Keep a local copy so the message can be shown or played immediately and later.
fn keep_copy(cx: &Context, id: &str, file: &OutgoingFile) -> Media {
    let files = &cx.tools.files;
    let media = file.media();
    let original = || Some(file.source.as_ref()?.to_string_lossy().into_owned());
    let local = files.save(id, &media, &file.data).ok().or_else(original);
    let thumbnail = file.thumbnail.as_ref();
    let thumb = thumbnail.and_then(|jpeg| files.save_thumbnail(id, jpeg).ok());
    Media {
        thumb,
        local,
        ..media
    }
}

/// Replace the temporary id with the final one (or mark the message as failed).
fn finish_send(cx: &Context, chat: &str, local_id: &str, result: Result<String, ChannelError>) {
    let mut st = cx.state();
    if let Some(m) = st.data.message_mut(chat, local_id) {
        match result {
            Ok(id) => {
                m.id.clone_from(&id);
                st.claim_time(&id);
            }
            Err(e) => {
                let notice = not_sent_notice(&e.to_string());
                m.text = format!("{}\n{notice}", m.text).trim().to_string();
            }
        }
    }
    st.data.dirty = true;
}

/// What a reply to message `id` carries, and the quote to show on our copy.
fn reply_context(st: &AppState, chat: &str, id: &str) -> Option<(ReplyTo, Quote)> {
    let chat = st.data.people.canonical(chat);
    let original = st.data.message(&chat, id)?;
    if !original.can_reply() || original.waiting {
        return None;
    }
    let sender = if original.from_me {
        st.data.people.me.first().cloned()
    } else if st.data.is_group(&chat) {
        original.sender_id.clone()
    } else {
        Some(chat)
    };
    let quote = Quote::of(original, sender.clone());
    let reply = ReplyTo {
        id: id.to_string(),
        sender,
        text: original.text.clone(),
        mentions: original.mentions.clone(),
        media: original.media.clone(),
    };
    Some((reply, quote))
}

pub async fn edit(cx: &Context, edits: &dyn Edits, id: &str, draft: &Draft) {
    let old = {
        let mut st = cx.state();
        let old = st.data.message(&draft.chat, id).cloned();
        st.data
            .apply_edit(&draft.chat, id, &draft.text, &draft.mentions);
        old
    };
    if let Err(e) = edits.edit(id, &outgoing(draft, None)).await {
        let mut st = cx.state();
        if let (Some(m), Some(old)) = (st.data.message_mut(&draft.chat, id), old) {
            m.text = old.text;
            m.mentions = old.mentions;
            m.edited = old.edited;
        }
        st.toast = Some(localized_with(TextKey::CouldNotEdit, e.to_string()));
    }
}

pub async fn delete_for_everyone(cx: &Context, deletions: &dyn Deletions, chat: &str, id: &str) {
    match deletions.delete_for_everyone(chat, id).await {
        Ok(()) => cx.state().data.apply_deletion(chat, id),
        Err(e) => cx.toast(localized_with(TextKey::CouldNotDelete, e.to_string())),
    }
}

pub async fn delete_for_me(cx: &Context, deletions: &dyn Deletions, message: &MessageRef) {
    let was_sent = {
        let mut st = cx.state();
        let known = st.data.message(&message.chat, &message.id);
        let was_sent = known.is_some_and(Message::is_sent);
        st.data.remove_message(&message.chat, &message.id);
        was_sent
    };
    // The other devices know nothing of a message that was not sent.
    if !was_sent {
        return;
    }
    if let Err(e) = deletions.delete_for_me(message).await {
        log::warn!("deleting on the other devices failed: {e}");
    }
}

/// How to tell the channel which message this is.
pub fn reference(st: &AppState, chat: &str, message: &Message) -> MessageRef {
    let others_in_group = st.data.is_group(chat) && !message.from_me;
    MessageRef {
        chat: chat.to_string(),
        id: message.id.clone(),
        from_me: message.from_me,
        sender: message.sender_id.clone().filter(|_| others_in_group),
        ts: message.ts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::MediaKind;
    use crate::testing::{ANA, FakeChannel, GROUP, ME, MY_ALIAS, context, message, mine};

    fn received(cx: &Context, chat: &str, id: &str, text: &str) {
        let message = Message {
            sender_id: Some(ANA.into()),
            text: text.into(),
            ..message(id, 1)
        };
        cx.state().data.push_message(chat, message, true);
    }

    fn draft(chat: &str, text: &str) -> Draft {
        Draft {
            chat: chat.into(),
            text: text.into(),
            ..Default::default()
        }
    }

    fn reply(chat: &str, text: &str, to: &str) -> Draft {
        Draft {
            reply_to: Some(to.into()),
            ..draft(chat, text)
        }
    }

    fn last(cx: &Context, chat: &str) -> Message {
        cx.state().data.chats[chat].messages.last().unwrap().clone()
    }

    fn photo() -> OutgoingFile {
        OutgoingFile {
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
    async fn a_sent_text_gets_the_id_of_the_channel() {
        let (cx, channel) = (context(), FakeChannel::default());
        send_text(&cx, &channel, &draft(ANA, "hello"), true).await;
        let m = last(&cx, ANA);
        assert_eq!(
            (m.id.as_str(), m.text.as_str(), m.from_me),
            ("sent-1", "hello", true)
        );
        assert_eq!(channel.calls(), ["text hello"]);
    }

    #[tokio::test]
    async fn a_text_that_fails_stays_in_the_chat_with_the_reason() {
        let (cx, channel) = (context(), FakeChannel::offline());
        send_text(&cx, &channel, &draft(ANA, "hello"), true).await;
        let m = last(&cx, ANA);
        assert!(!m.is_sent());
        assert_eq!(m.text, "hello\n⚠ Not sent: offline");
    }

    #[tokio::test]
    async fn the_time_of_a_sent_text_does_not_depend_on_the_clock() {
        for clock_error in [360, -360] {
            let (cx, channel) = (context(), FakeChannel::default());
            // What this computer would call "now", if its clock were wrong.
            let real = chrono::Utc::now().timestamp() - clock_error;
            send_text(&cx, &channel, &draft(ANA, "question"), true).await;
            {
                let mut st = cx.state();
                st.clock.set(real);
                st.confirm_time("sent-1", real);
            }
            assert_eq!(last(&cx, ANA).ts, real);
            // The next one is right even before it is confirmed.
            send_text(&cx, &channel, &draft(ANA, "more"), true).await;
            let m = last(&cx, ANA);
            assert_eq!(m.text, "more");
            assert!((m.ts - real).abs() <= 1);
        }
    }

    #[tokio::test]
    async fn a_time_confirmed_before_the_id_is_known_is_used() {
        let (cx, channel) = (context(), FakeChannel::default());
        cx.state().confirm_time("sent-1", 100);
        send_text(&cx, &channel, &draft(ANA, "hello"), true).await;
        assert_eq!(last(&cx, ANA).ts, 100);
    }

    #[tokio::test]
    async fn a_link_goes_out_with_its_card_unless_it_was_closed() {
        let (cx, channel) = (context(), FakeChannel::default());
        send_text(&cx, &channel, &draft(ANA, "see https://example.com"), true).await;
        assert_eq!(last(&cx, ANA).link.unwrap().title, "Title");
        send_text(&cx, &channel, &draft(ANA, "see https://example.com"), false).await;
        assert!(last(&cx, ANA).link.is_none());
        assert_eq!(
            channel.calls(),
            [
                "text see https://example.com + card",
                "text see https://example.com"
            ]
        );
    }

    #[tokio::test]
    async fn a_reply_quotes_the_original_message() {
        let (cx, channel) = (context(), FakeChannel::default());
        received(&cx, GROUP, "q", "question");
        send_text(&cx, &channel, &reply(GROUP, "answer", "q"), true).await;
        let quote = last(&cx, GROUP).quote.unwrap();
        assert_eq!((quote.id.as_str(), quote.text.as_str()), ("q", "question"));
        assert_eq!(channel.calls(), [format!("text answer > q of {ANA}")]);
    }

    #[tokio::test]
    async fn our_own_messages_are_quoted_with_our_number() {
        let (cx, channel) = (context(), FakeChannel::default());
        cx.state().data.people.me = vec![ME.into(), MY_ALIAS.into()];
        send_text(&cx, &channel, &draft(ANA, "one"), true).await;
        send_text(&cx, &channel, &reply(ANA, "two", "sent-1"), true).await;
        assert_eq!(channel.calls()[1], format!("text two > sent-1 of {ME}"));
    }

    #[test]
    fn messages_not_sent_yet_or_deleted_cannot_be_quoted() {
        let cx = context();
        received(&cx, ANA, "local-1", "x");
        received(&cx, ANA, "b", "y");
        let mut st = cx.state();
        st.data.apply_deletion(ANA, "b");
        assert!(reply_context(&st, ANA, "local-1").is_none());
        assert!(reply_context(&st, ANA, "b").is_none());
        assert!(reply_context(&st, ANA, "unknown").is_none());
    }

    #[tokio::test]
    async fn a_sent_photo_keeps_a_local_copy() {
        let (cx, channel) = (context(), FakeChannel::default());
        send_file(&cx, &channel, &photo(), &draft(ANA, "caption")).await;
        let m = last(&cx, ANA);
        let media = m.media.unwrap();
        assert_eq!((m.id.as_str(), m.text.as_str()), ("sent-1", "caption"));
        assert_eq!(media.source, "uploaded");
        assert!(media.local.is_some() && media.thumb.is_some());
        assert!(!cx.state().transfers.is_in_progress(&m.id));
    }

    #[tokio::test]
    async fn an_edit_that_fails_is_undone() {
        let cx = context();
        received(&cx, ANA, "a", "old");
        edit(&cx, &FakeChannel::offline(), "a", &draft(ANA, "new")).await;
        let m = last(&cx, ANA);
        assert_eq!((m.text.as_str(), m.edited), ("old", false));
        assert!(cx.state().toast.is_some());

        edit(&cx, &FakeChannel::default(), "a", &draft(ANA, "new")).await;
        let m = last(&cx, ANA);
        assert_eq!((m.text.as_str(), m.edited), ("new", true));
    }

    #[tokio::test]
    async fn a_message_is_deleted_for_everyone_only_if_the_channel_agrees() {
        let cx = context();
        received(&cx, ANA, "a", "text");
        delete_for_everyone(&cx, &FakeChannel::offline(), ANA, "a").await;
        assert!(!last(&cx, ANA).deleted);
        delete_for_everyone(&cx, &FakeChannel::default(), ANA, "a").await;
        assert!(last(&cx, ANA).deleted);
    }

    #[tokio::test]
    async fn deleting_for_me_is_told_only_if_the_message_was_sent() {
        let (cx, channel) = (context(), FakeChannel::default());
        for id in [Message::temporary_id(1), "sent".into()] {
            cx.state().data.push_message(ANA, mine(&id, 1), false);
            let message = last(&cx, ANA);
            let message = reference(&cx.state(), ANA, &message);
            delete_for_me(&cx, &channel, &message).await;
            assert!(cx.state().data.message(ANA, &id).is_none());
        }
        assert_eq!(channel.calls(), ["delete for me sent"]);
    }

    #[test]
    fn only_what_others_say_in_a_group_needs_its_author() {
        let cx = context();
        received(&cx, GROUP, "a", "hi");
        received(&cx, ANA, "a", "hi");
        let st = cx.state();
        let sender = |chat| reference(&st, chat, st.data.message(chat, "a").unwrap()).sender;
        assert_eq!(sender(GROUP).as_deref(), Some(ANA));
        assert_eq!(sender(ANA), None);
    }
}
