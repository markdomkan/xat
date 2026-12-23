//! The `WhatsApp` port on top of the `whatsapp-rust` client.

use super::{media, reupload};
use crate::application::ports::{
    DownloadError, ExpiredMedia, Fetched, HistoryAnchor, Outgoing, ReactionTarget, ReplyTo,
    SentMedia, WhatsApp, WhatsAppError,
};
use crate::domain::Media;
use crate::texts::{TextKey, localized_with};
use std::sync::Arc;
use whatsapp_rust::UploadOptions;
use whatsapp_rust::prelude::*;
use whatsapp_rust::waproto::buffa::MessageField;

#[derive(Clone)]
pub struct Account(pub Arc<Client>);

fn error(e: impl std::fmt::Display) -> WhatsAppError {
    WhatsAppError(e.to_string())
}

fn parse(jid: &str) -> Result<Jid, WhatsAppError> {
    jid.parse()
        .map_err(|e| WhatsAppError(format!("invalid chat {jid}: {e}")))
}

/// What goes beside the body of an outgoing message: what it answers and who it mentions.
pub fn outgoing_context(reply: Option<&ReplyTo>, mentions: &[String]) -> Option<wa::ContextInfo> {
    if reply.is_none() && mentions.is_empty() {
        return None;
    }
    let mut context = reply.map(context_info).unwrap_or_default();
    context.mentioned_jid = mentions.to_vec();
    Some(context)
}

/// The quote inside an outgoing reply, like WhatsApp Web writes it.
pub fn context_info(reply: &ReplyTo) -> wa::ContextInfo {
    let body = reply
        .media
        .as_ref()
        .filter(|m| !m.proto.is_empty())
        .and_then(media::stored_message)
        .unwrap_or_else(|| {
            if reply.mentions.is_empty() {
                return wa::Message::text(&reply.text);
            }
            let context = wa::ContextInfo {
                mentioned_jid: reply.mentions.clone(),
                ..Default::default()
            };
            wa::Message::text_with_context(&reply.text, context)
        });
    wa::ContextInfo {
        stanza_id: Some(reply.id.clone()),
        participant: reply.participant.clone(),
        quoted_message: MessageField::from_box(body.prepare_for_quote()),
        ..Default::default()
    }
}

impl Account {
    /// A text with the preview card of its link.
    async fn text_with_card(
        &self,
        text: &str,
        card: &Fetched,
        context: Option<wa::ContextInfo>,
    ) -> wa::Message {
        let mut ext = wa::message::ExtendedTextMessage {
            text: Some(text.to_string()),
            matched_text: Some(card.matched.clone()),
            title: Some(card.title.clone()).filter(|s| !s.is_empty()),
            description: Some(card.description.clone()).filter(|s| !s.is_empty()),
            jpeg_thumbnail: card.thumb.clone(),
            preview_type: Some(wa::message::extended_text_message::PreviewType::NONE),
            context_info: context.map(MessageField::some).unwrap_or_default(),
            ..Default::default()
        };
        // The large thumbnail goes up like media, encrypted; phones show it as a big card.
        if let Some((hq, w, h)) = &card.hq {
            let kind = whatsapp_rust::download::MediaType::LinkThumbnail;
            match self
                .0
                .upload(hq.clone(), kind, UploadOptions::default())
                .await
            {
                Ok(up) => {
                    ext.thumbnail_direct_path = Some(up.direct_path);
                    ext.thumbnail_sha256 = Some(up.file_sha256.to_vec());
                    ext.thumbnail_enc_sha256 = Some(up.file_enc_sha256.to_vec());
                    ext.media_key = Some(up.media_key.to_vec());
                    ext.media_key_timestamp = Some(up.media_key_timestamp);
                    ext.thumbnail_width = Some(*w);
                    ext.thumbnail_height = Some(*h);
                }
                Err(e) => {
                    log::warn!("link thumbnail upload failed, sending the small one only: {e}")
                }
            }
        }
        wa::Message {
            extended_text_message: MessageField::some(ext),
            ..Default::default()
        }
    }
}

impl WhatsApp for Account {
    async fn log_out(&self) {
        self.0.logout().await;
    }

    async fn send_text(
        &self,
        chat: &str,
        text: &str,
        mentions: &[String],
        reply_to: Option<&ReplyTo>,
        card: Option<&Fetched>,
    ) -> Result<String, WhatsAppError> {
        let jid = parse(chat)?;
        let context = outgoing_context(reply_to, mentions);
        let body = match (card, context) {
            (Some(card), context) => self.text_with_card(text, card, context).await,
            (None, Some(context)) => wa::Message::text_with_context(text, context),
            (None, None) => wa::Message::text(text),
        };
        let sent = self.0.send_message(jid, body).await.map_err(error)?;
        Ok(sent.message_id)
    }

    async fn send_media(
        &self,
        chat: &str,
        file: &Outgoing,
        caption: &str,
        mentions: &[String],
        reply_to: Option<&ReplyTo>,
    ) -> Result<SentMedia, WhatsAppError> {
        let jid = parse(chat)?;
        let kind = media::media_type(file.kind);
        let up = self
            .0
            .upload(file.data.clone(), kind, UploadOptions::default())
            .await
            .map_err(|e| WhatsAppError(format!("upload failed: {e}")))?;
        let mut msg = media::build_message(file, &up, caption);
        let proto = media::stored_proto(&msg);
        if let Some(context) = outgoing_context(reply_to, mentions) {
            msg.set_context_info(context);
        }
        let sent = self.0.send_message(jid, msg).await.map_err(error)?;
        Ok(SentMedia {
            id: sent.message_id,
            proto,
        })
    }

    async fn edit(
        &self,
        chat: &str,
        id: &str,
        text: &str,
        mentions: &[String],
    ) -> Result<(), WhatsAppError> {
        let body = match outgoing_context(None, mentions) {
            Some(context) => wa::Message::text_with_context(text, context),
            None => wa::Message::text(text),
        };
        self.0
            .edit_message(parse(chat)?, id.to_string(), body)
            .await
            .map_err(error)?;
        Ok(())
    }

    async fn react(&self, target: &ReactionTarget, emoji: &str) -> Result<(), WhatsAppError> {
        let key = wa::MessageKey {
            remote_jid: Some(target.chat.clone()),
            from_me: Some(target.from_me),
            id: Some(target.id.clone()),
            participant: target.participant.clone(),
        };
        self.0
            .send_reaction(parse(&target.chat)?, key, emoji)
            .await
            .map_err(error)?;
        Ok(())
    }

    async fn delete_for_everyone(&self, chat: &str, id: &str) -> Result<(), WhatsAppError> {
        let who = whatsapp_rust::send::RevokeType::Sender;
        self.0
            .revoke_message(parse(chat)?, id.to_string(), who)
            .await
            .map_err(error)
    }

    async fn delete_for_me(
        &self,
        chat: &str,
        id: &str,
        from_me: bool,
        sender: Option<&str>,
        ts: i64,
    ) -> Result<(), WhatsAppError> {
        let sender = sender.and_then(|s| s.parse::<Jid>().ok());
        self.0
            .chat_actions()
            .delete_message_for_me(&parse(chat)?, sender.as_ref(), id, from_me, true, Some(ts))
            .await
            .map_err(error)?;
        Ok(())
    }

    async fn mark_read(
        &self,
        chat: &str,
        sender: Option<&str>,
        ids: &[String],
    ) -> Result<(), WhatsAppError> {
        let sender = sender.and_then(|s| s.parse::<Jid>().ok());
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        self.0
            .mark_as_read(&parse(chat)?, sender.as_ref(), &ids)
            .await
            .map_err(error)?;
        Ok(())
    }

    async fn request_history(
        &self,
        chat: &str,
        anchor: &HistoryAnchor,
        count: i32,
    ) -> Result<(), WhatsAppError> {
        self.0
            .fetch_message_history(
                &parse(chat)?,
                &anchor.id,
                anchor.from_me,
                anchor.ts * 1000,
                count,
            )
            .await
            .map_err(error)?;
        Ok(())
    }

    async fn download(&self, media: &Media) -> Result<Vec<u8>, DownloadError> {
        media::download(&self.0, media).await.map_err(|e| {
            if media::is_expired(&e) {
                DownloadError::Expired(e.to_string())
            } else {
                DownloadError::Failed(e.to_string())
            }
        })
    }

    async fn reupload(&self, expired: &ExpiredMedia<'_>) -> Result<Media, WhatsAppError> {
        let failed =
            |e: &str| WhatsAppError(localized_with(TextKey::DownloadFailed, e.to_string()));
        let key = media::media_key(expired.media).ok_or_else(|| failed("the media has no key"))?;
        let direct_path = reupload::request(&self.0, expired, &key)
            .await
            .map_err(WhatsAppError)?;
        let proto = media::with_direct_path(expired.media, &direct_path)
            .ok_or_else(|| failed("could not update the media path"))?;
        Ok(Media {
            proto,
            ..expired.media.clone()
        })
    }

    async fn set_online(&self, online: bool) -> Result<(), WhatsAppError> {
        // While the QR code is shown there is a connection, but no account to announce.
        if !self.0.is_logged_in() {
            return Err(WhatsAppError("not logged in".into()));
        }
        let presence = self.0.presence();
        let set = if online {
            presence.set_available().await
        } else {
            presence.set_unavailable().await
        };
        set.map_err(error)
    }

    async fn set_following(&self, jid: &str, following: bool) -> Result<(), WhatsAppError> {
        if !self.0.is_logged_in() {
            return Err(WhatsAppError("not logged in".into()));
        }
        let (jid, presence) = (parse(jid)?, self.0.presence());
        let set = if following {
            presence.subscribe(jid).await
        } else {
            presence.unsubscribe(&jid).await
        };
        set.map_err(error)
    }

    async fn profile_picture(&self, jid: &str) -> Result<Option<Vec<u8>>, WhatsAppError> {
        let found = self
            .0
            .contacts()
            .get_profile_picture(&parse(jid)?, true)
            .await;
        let Some(picture) = found.map_err(error)?.filter(|p| !p.url.is_empty()) else {
            return Ok(None);
        };
        let get = move || -> anyhow::Result<Vec<u8>> {
            Ok(ureq::get(&picture.url).call()?.into_body().read_to_vec()?)
        };
        let bytes = tokio::task::spawn_blocking(get).await.map_err(error)?;
        bytes.map(Some).map_err(error)
    }
}
