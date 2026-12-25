//! `Media::source`: the part of the message that says where a file is and how to decrypt it.

use crate::domain::Media;
use anyhow::Context;
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use whatsapp_rust::download::Downloadable;
use whatsapp_rust::prelude::*;
use whatsapp_rust::waproto::codec;

/// Does the same with whichever kind of media a message has. `None` if it has none.
macro_rules! with_media {
    ($message:expr, $get:ident, $media:ident => $result:expr) => {
        if let Some($media) = $message.image_message.$get() {
            Some($result)
        } else if let Some($media) = $message.video_message.$get() {
            Some($result)
        } else if let Some($media) = $message.audio_message.$get() {
            Some($result)
        } else if let Some($media) = $message.document_message.$get() {
            Some($result)
        } else if let Some($media) = $message.sticker_message.$get() {
            Some($result)
        } else {
            None
        }
    };
}

/// A message with only its media, without the thumbnail (it is on disk) or the quote.
pub struct Source(wa::Message);

impl Source {
    pub fn of(message: &wa::Message) -> Self {
        let mut message = wa::Message {
            image_message: message.image_message.clone(),
            video_message: message.video_message.clone(),
            audio_message: message.audio_message.clone(),
            document_message: message.document_message.clone(),
            sticker_message: message.sticker_message.clone(),
            ..Default::default()
        };
        with_media!(message, as_option_mut, m => m.context_info = MessageField::default());
        if let Some(m) = message.image_message.as_option_mut() {
            m.jpeg_thumbnail = None;
        }
        if let Some(m) = message.video_message.as_option_mut() {
            m.jpeg_thumbnail = None;
        }
        if let Some(m) = message.document_message.as_option_mut() {
            m.jpeg_thumbnail = None;
        }
        if let Some(m) = message.sticker_message.as_option_mut() {
            m.png_thumbnail = None;
        }
        Self(message)
    }

    pub fn read(media: &Media) -> anyhow::Result<Self> {
        let bytes = BASE64.decode(&media.source)?;
        Ok(Self(codec::message_decode(&bytes)?))
    }

    pub fn encode(&self) -> String {
        BASE64.encode(codec::message_to_vec(&self.0))
    }

    pub async fn download(&self, client: &Client) -> anyhow::Result<Vec<u8>> {
        let media = with_media!(self.0, as_option, m => m as &dyn Downloadable);
        client
            .download(media.context("no downloadable media")?)
            .await
    }

    /// Needed to ask the phone to upload the media again.
    pub fn media_key(&self) -> Option<Vec<u8>> {
        let key = with_media!(self.0, as_option, m => m.media_key.clone());
        key.flatten().filter(|key| !key.is_empty())
    }

    /// The same media in another place, after the phone uploaded it again.
    pub fn moved_to(mut self, direct_path: String) -> Self {
        with_media!(self.0, as_option_mut, m => {
            m.direct_path = Some(direct_path);
            m.url = None;
        });
        self
    }

    /// A message that a reply can quote, with the thumbnail put back.
    pub fn into_quotable(self, thumbnail: Option<Vec<u8>>) -> wa::Message {
        let mut message = self.0;
        if let Some(m) = message.image_message.as_option_mut() {
            m.jpeg_thumbnail = thumbnail;
        } else if let Some(m) = message.video_message.as_option_mut() {
            m.jpeg_thumbnail = thumbnail;
        }
        message
    }
}

/// The waveform that comes inside a voice note: 64 levels, from 0 to 100.
pub fn waveform(media: &Media) -> Option<Vec<u8>> {
    let Source(message) = Source::read(media).ok()?;
    let waveform = message.audio_message.as_option()?.waveform.clone();
    waveform.filter(|w| !w.is_empty())
}
