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
#[path = "../../tests/unit/application/messages.rs"]
mod tests;
