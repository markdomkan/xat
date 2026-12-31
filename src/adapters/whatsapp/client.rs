//! The ports of a channel on top of the `whatsapp-rust` client.

use super::media::{self, Source};
use super::{WhatsApp, reupload};
use crate::application::ports::{
    Attachments, Channel, ChannelError, Deletions, DownloadError, Edits, ExpiredMedia, History,
    Jpeg, LinkCard, Login, MessageRef, OutgoingFile, OutgoingText, Pictures, Presence, Reactions,
    ReadReceipts, ReplyTo, SentMedia,
};
use crate::domain::Media;
use crate::texts::{TextKey, localized_with};
use async_trait::async_trait;
use std::sync::Arc;
use whatsapp_rust::UploadOptions;
use whatsapp_rust::download::MediaType;
use whatsapp_rust::prelude::*;
use whatsapp_rust::waproto::buffa::MessageField;

fn error(e: impl std::fmt::Display) -> ChannelError {
    ChannelError(e.to_string())
}

fn parse(id: &str) -> Result<Jid, ChannelError> {
    id.parse()
        .map_err(|e| ChannelError(format!("invalid identifier {id}: {e}")))
}

/// What goes beside the body of an outgoing message: what it answers and who it mentions.
pub fn outgoing_context(reply: Option<&ReplyTo>, mentions: &[String]) -> Option<wa::ContextInfo> {
    if reply.is_none() && mentions.is_empty() {
        return None;
    }
    let mut context = reply.map_or_default(context_info);
    context.mentioned_jid = mentions.to_vec();
    Some(context)
}

/// The quote inside an outgoing reply, like WhatsApp Web writes it.
pub fn context_info(reply: &ReplyTo) -> wa::ContextInfo {
    let body = reply.media.as_ref().and_then(quoted_media);
    let body = body.unwrap_or_else(|| text_message(&reply.text, &reply.mentions, None));
    wa::ContextInfo {
        stanza_id: Some(reply.id.clone()),
        participant: reply.sender.clone(),
        quoted_message: MessageField::from_box(body.prepare_for_quote()),
        ..Default::default()
    }
}

fn quoted_media(media: &Media) -> Option<wa::Message> {
    let source = Source::read(media)
        .ok()
        .filter(|_| !media.source.is_empty())?;
    let thumbnail = media.thumb.as_ref().and_then(|p| std::fs::read(p).ok());
    Some(source.into_quotable(thumbnail))
}

fn text_message(text: &str, mentions: &[String], reply: Option<&ReplyTo>) -> wa::Message {
    match outgoing_context(reply, mentions) {
        Some(context) => wa::Message::text_with_context(text, context),
        None => wa::Message::text(text),
    }
}

impl WhatsApp {
    /// A text with the preview card of its link.
    async fn text_with_card(&self, text: &OutgoingText<'_>, card: &LinkCard) -> wa::Message {
        let preview = &card.preview;
        let context = outgoing_context(text.reply_to, text.mentions);
        let mut message = wa::message::ExtendedTextMessage {
            text: Some(text.text.to_string()),
            matched_text: Some(preview.url.clone()),
            title: Some(preview.title.clone()).filter(|s| !s.is_empty()),
            description: Some(preview.description.clone()).filter(|s| !s.is_empty()),
            jpeg_thumbnail: card.thumbnail.clone(),
            preview_type: Some(wa::message::extended_text_message::PreviewType::NONE),
            context_info: context.map_or_default(MessageField::some),
            ..Default::default()
        };
        if let Some(large) = &card.large_thumbnail
            && let Err(e) = self.add_large_thumbnail(&mut message, large).await
        {
            log::warn!("link thumbnail upload failed, sending the small one only: {e}");
        }
        wa::Message {
            extended_text_message: MessageField::some(message),
            ..Default::default()
        }
    }

    /// It goes up like media, encrypted; phones show it as a big card.
    async fn add_large_thumbnail(
        &self,
        message: &mut wa::message::ExtendedTextMessage,
        large: &Jpeg,
    ) -> anyhow::Result<()> {
        let kind = MediaType::LinkThumbnail;
        let options = UploadOptions::default();
        let upload = self
            .client()
            .await?
            .upload(large.data.clone(), kind, options)
            .await?;
        message.thumbnail_direct_path = Some(upload.direct_path);
        message.thumbnail_sha256 = Some(upload.file_sha256.to_vec());
        message.thumbnail_enc_sha256 = Some(upload.file_enc_sha256.to_vec());
        message.media_key = Some(upload.media_key.to_vec());
        message.media_key_timestamp = Some(upload.media_key_timestamp);
        message.thumbnail_width = Some(large.width);
        message.thumbnail_height = Some(large.height);
        Ok(())
    }

    /// While the QR code is shown there is a connection, but nobody to be online.
    async fn logged_in(&self) -> Result<Arc<Client>, ChannelError> {
        let client = self.client().await?;
        if client.is_logged_in() {
            Ok(client)
        } else {
            Err(ChannelError("not logged in".into()))
        }
    }
}

#[async_trait]
impl Channel for WhatsApp {
    fn login(&self) -> &dyn Login {
        &self.login
    }

    async fn send_text(
        &self,
        text: &OutgoingText<'_>,
        card: Option<&LinkCard>,
    ) -> Result<String, ChannelError> {
        let chat = parse(text.chat)?;
        let body = match card {
            Some(card) => self.text_with_card(text, card).await,
            None => text_message(text.text, text.mentions, text.reply_to),
        };
        let client = self.client().await?;
        let sent = client.send_message(chat, body).await.map_err(error)?;
        Ok(sent.message_id)
    }

    fn attachments(&self) -> Option<&dyn Attachments> {
        Some(self)
    }

    fn edits(&self) -> Option<&dyn Edits> {
        Some(self)
    }

    fn deletions(&self) -> Option<&dyn Deletions> {
        Some(self)
    }

    fn reactions(&self) -> Option<&dyn Reactions> {
        Some(self)
    }

    fn read_receipts(&self) -> Option<&dyn ReadReceipts> {
        Some(self)
    }

    fn history(&self) -> Option<&dyn History> {
        Some(self)
    }

    fn presence(&self) -> Option<&dyn Presence> {
        Some(self)
    }

    fn pictures(&self) -> Option<&dyn Pictures> {
        Some(self)
    }
}

#[async_trait]
impl Attachments for WhatsApp {
    async fn send_media(
        &self,
        file: &OutgoingFile,
        caption: &OutgoingText<'_>,
    ) -> Result<SentMedia, ChannelError> {
        let chat = parse(caption.chat)?;
        let kind = media::media_type(file.kind);
        let options = UploadOptions::default();
        let client = self.client().await?;
        let upload = client.upload(file.data.clone(), kind, options).await;
        let upload = upload.map_err(|e| ChannelError(format!("upload failed: {e}")))?;
        let mut message = media::build_message(file, &upload, caption.text);
        let source = Source::of(&message).encode();
        if let Some(context) = outgoing_context(caption.reply_to, caption.mentions) {
            message.set_context_info(context);
        }
        let sent = client.send_message(chat, message).await.map_err(error)?;
        Ok(SentMedia {
            id: sent.message_id,
            source,
        })
    }

    async fn download(&self, media: &Media) -> Result<Vec<u8>, DownloadError> {
        let source = Source::read(media).map_err(|e| DownloadError::Failed(e.to_string()))?;
        let client = self.client().await;
        let client = client.map_err(|e| DownloadError::Failed(e.to_string()))?;
        source.download(&client).await.map_err(|e| {
            if media::is_expired(&e) {
                DownloadError::Expired(e.to_string())
            } else {
                DownloadError::Failed(e.to_string())
            }
        })
    }

    async fn reupload(&self, expired: &ExpiredMedia<'_>) -> Result<Media, ChannelError> {
        let failed = |e: String| ChannelError(localized_with(TextKey::DownloadFailed, e));
        let source = Source::read(expired.media).map_err(|e| failed(e.to_string()))?;
        let key = source.media_key();
        let key = key.ok_or_else(|| failed("the media has no key".into()))?;
        let direct_path = reupload::request(&*self.client().await?, expired, &key).await;
        let direct_path = direct_path.map_err(ChannelError)?;
        Ok(Media {
            source: source.moved_to(direct_path).encode(),
            ..expired.media.clone()
        })
    }
}

#[async_trait]
impl Edits for WhatsApp {
    async fn edit(&self, id: &str, text: &OutgoingText<'_>) -> Result<(), ChannelError> {
        let body = text_message(text.text, text.mentions, None);
        let client = self.client().await?;
        let sent = client.edit_message(parse(text.chat)?, id, body);
        sent.await.map_err(error)?;
        Ok(())
    }
}

#[async_trait]
impl Deletions for WhatsApp {
    async fn delete_for_everyone(&self, chat: &str, id: &str) -> Result<(), ChannelError> {
        let who = whatsapp_rust::send::RevokeType::Sender;
        let client = self.client().await?;
        let deleted = client.revoke_message(parse(chat)?, id, who);
        deleted.await.map_err(error)
    }

    async fn delete_for_me(&self, message: &MessageRef) -> Result<(), ChannelError> {
        let MessageRef {
            id, from_me, ts, ..
        } = message;
        let chat = parse(&message.chat)?;
        let sender = message.sender.as_deref().map(parse).transpose()?;
        self.client()
            .await?
            .chat_actions()
            .delete_message_for_me(&chat, sender.as_ref(), id, *from_me, true, Some(*ts))
            .await
            .map_err(error)?;
        Ok(())
    }
}

#[async_trait]
impl Reactions for WhatsApp {
    async fn react(&self, message: &MessageRef, emoji: &str) -> Result<(), ChannelError> {
        let key = wa::MessageKey {
            remote_jid: Some(message.chat.clone()),
            from_me: Some(message.from_me),
            id: Some(message.id.clone()),
            participant: message.sender.clone(),
        };
        let client = self.client().await?;
        let sent = client.send_reaction(parse(&message.chat)?, key, emoji);
        sent.await.map_err(error)?;
        Ok(())
    }
}

#[async_trait]
impl ReadReceipts for WhatsApp {
    async fn mark_read(
        &self,
        chat: &str,
        sender: Option<&str>,
        ids: &[String],
    ) -> Result<(), ChannelError> {
        let sender = sender.map(parse).transpose()?;
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        self.client()
            .await?
            .mark_as_read(&parse(chat)?, sender.as_ref(), &ids)
            .await
            .map_err(error)?;
        Ok(())
    }
}

#[async_trait]
impl History for WhatsApp {
    async fn request_history(&self, before: &MessageRef, count: u32) -> Result<(), ChannelError> {
        let chat = parse(&before.chat)?;
        let (from_me, ms) = (before.from_me, before.ts * 1000);
        self.client()
            .await?
            .fetch_message_history(&chat, &before.id, from_me, ms, count as i32)
            .await
            .map_err(error)?;
        Ok(())
    }
}

#[async_trait]
impl Presence for WhatsApp {
    async fn set_online(&self, online: bool) -> Result<(), ChannelError> {
        let client = self.logged_in().await?;
        let presence = client.presence();
        let set = if online {
            presence.set_available().await
        } else {
            presence.set_unavailable().await
        };
        set.map_err(error)
    }

    async fn set_following(&self, person: &str, following: bool) -> Result<(), ChannelError> {
        let client = self.logged_in().await?;
        let (person, presence) = (parse(person)?, client.presence());
        let set = if following {
            presence.subscribe(person).await
        } else {
            presence.unsubscribe(&person).await
        };
        set.map_err(error)
    }
}

#[async_trait]
impl Pictures for WhatsApp {
    async fn profile_picture(&self, id: &str) -> Result<Option<Vec<u8>>, ChannelError> {
        let client = self.client().await?;
        let contacts = client.contacts();
        let found = contacts.get_profile_picture(&parse(id)?, true).await;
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
