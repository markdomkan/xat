//! Media helpers: extracting media metadata from incoming messages, persisting
//! what is needed to download it later, and building outgoing media messages.

use super::folder;
use crate::adapters::storage::safe_name;
use crate::application::ports::Outgoing;
use crate::domain::{Media, MediaKind};
use base64::Engine;
use whatsapp_rust::prelude::*;
use whatsapp_rust::upload::UploadResponse;
use whatsapp_rust::waproto::codec;

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

pub fn write_thumb(msg_id: &str, bytes: &Option<Vec<u8>>, ext: &str) -> Option<String> {
    let bytes = bytes.as_ref().filter(|b| !b.is_empty())?;
    let path = folder()
        .media()
        .join(format!("{}.thumb.{ext}", safe_name(msg_id)));
    if !path.exists() {
        std::fs::write(&path, bytes).ok()?;
    }
    Some(path.to_string_lossy().into_owned())
}

fn encode(msg: wa::Message) -> String {
    B64.encode(codec::message_to_vec(&msg))
}

/// Returns the media descriptor and caption of a message, if it carries media.
pub fn extract(message: &wa::Message, msg_id: &str) -> Option<(Media, String)> {
    let base = message.get_base_message();

    if let Some(m) = base.image_message.as_option() {
        let thumb = write_thumb(msg_id, &m.jpeg_thumbnail, "jpg");
        let mut m = m.clone();
        m.jpeg_thumbnail = None;
        m.context_info = Default::default();
        let caption = m.caption.clone().unwrap_or_default();
        let media = Media {
            kind: MediaKind::Image,
            mime: m.mimetype.clone().unwrap_or_else(|| "image/jpeg".into()),
            file_name: None,
            size: m.file_length.unwrap_or(0),
            width: m.width.unwrap_or(0),
            height: m.height.unwrap_or(0),
            seconds: 0,
            thumb,
            local: None,
            transcript: None,
            proto: encode(wa::Message {
                image_message: MessageField::some(m),
                ..Default::default()
            }),
        };
        return Some((media, caption));
    }
    if let Some(m) = base.video_message.as_option() {
        let thumb = write_thumb(msg_id, &m.jpeg_thumbnail, "jpg");
        let mut m = m.clone();
        m.jpeg_thumbnail = None;
        m.context_info = Default::default();
        let caption = m.caption.clone().unwrap_or_default();
        let media = Media {
            kind: if m.gif_playback.unwrap_or(false) {
                MediaKind::Gif
            } else {
                MediaKind::Video
            },
            mime: m.mimetype.clone().unwrap_or_else(|| "video/mp4".into()),
            file_name: None,
            size: m.file_length.unwrap_or(0),
            width: m.width.unwrap_or(0),
            height: m.height.unwrap_or(0),
            seconds: m.seconds.unwrap_or(0),
            thumb,
            local: None,
            transcript: None,
            proto: encode(wa::Message {
                video_message: MessageField::some(m),
                ..Default::default()
            }),
        };
        return Some((media, caption));
    }
    if let Some(m) = base.audio_message.as_option() {
        let mut m = m.clone();
        m.context_info = Default::default();
        let media = Media {
            kind: if m.ptt.unwrap_or(false) {
                MediaKind::Voice
            } else {
                MediaKind::Audio
            },
            mime: m.mimetype.clone().unwrap_or_else(|| "audio/ogg".into()),
            file_name: None,
            size: m.file_length.unwrap_or(0),
            width: 0,
            height: 0,
            seconds: m.seconds.unwrap_or(0),
            thumb: None,
            local: None,
            transcript: None,
            proto: encode(wa::Message {
                audio_message: MessageField::some(m),
                ..Default::default()
            }),
        };
        return Some((media, String::new()));
    }
    if let Some(m) = base.document_message.as_option() {
        let thumb = write_thumb(msg_id, &m.jpeg_thumbnail, "jpg");
        let mut m = m.clone();
        m.jpeg_thumbnail = None;
        m.context_info = Default::default();
        let caption = m.caption.clone().unwrap_or_default();
        let media = Media {
            kind: MediaKind::Document,
            mime: m
                .mimetype
                .clone()
                .unwrap_or_else(|| "application/octet-stream".into()),
            file_name: m.file_name.clone().or_else(|| m.title.clone()),
            size: m.file_length.unwrap_or(0),
            width: 0,
            height: 0,
            seconds: 0,
            thumb,
            local: None,
            transcript: None,
            proto: encode(wa::Message {
                document_message: MessageField::some(m),
                ..Default::default()
            }),
        };
        return Some((media, caption));
    }
    if let Some(m) = base.sticker_message.as_option() {
        let thumb = write_thumb(msg_id, &m.png_thumbnail, "png");
        let mut m = m.clone();
        m.png_thumbnail = None;
        m.context_info = Default::default();
        let media = Media {
            kind: MediaKind::Sticker,
            mime: m.mimetype.clone().unwrap_or_else(|| "image/webp".into()),
            file_name: None,
            size: m.file_length.unwrap_or(0),
            width: m.width.unwrap_or(0),
            height: m.height.unwrap_or(0),
            seconds: 0,
            thumb,
            local: None,
            transcript: None,
            proto: encode(wa::Message {
                sticker_message: MessageField::some(m),
                ..Default::default()
            }),
        };
        return Some((media, String::new()));
    }
    None
}

/// The waveform WhatsApp ships inside voice notes (64 levels, 0..=100).
pub fn proto_waveform(media: &Media) -> Option<Vec<u8>> {
    let raw = B64.decode(&media.proto).ok()?;
    let msg = codec::message_decode(&raw).ok()?;
    msg.audio_message
        .as_option()?
        .waveform
        .clone()
        .filter(|w| !w.is_empty())
}

/// The stored body of a media message with its thumbnail put back, so a reply can quote it.
pub fn stored_message(media: &Media) -> Option<wa::Message> {
    let raw = B64.decode(&media.proto).ok()?;
    let mut msg = codec::message_decode(&raw).ok()?;
    if let Some(bytes) = media.thumb.as_ref().and_then(|p| std::fs::read(p).ok()) {
        if let Some(m) = msg.image_message.as_option_mut() {
            m.jpeg_thumbnail = Some(bytes);
        } else if let Some(m) = msg.video_message.as_option_mut() {
            m.jpeg_thumbnail = Some(bytes);
        }
    }
    Some(msg)
}

/// Download and decrypt the media of a stored message, writing it to the media
/// directory. Returns the local path.
pub async fn download(client: &Client, media: &Media) -> anyhow::Result<Vec<u8>> {
    let raw = B64.decode(&media.proto)?;
    let msg = codec::message_decode(&raw)?;
    let bytes = if let Some(m) = msg.image_message.as_option() {
        client.download(m).await?
    } else if let Some(m) = msg.video_message.as_option() {
        client.download(m).await?
    } else if let Some(m) = msg.audio_message.as_option() {
        client.download(m).await?
    } else if let Some(m) = msg.document_message.as_option() {
        client.download(m).await?
    } else if let Some(m) = msg.sticker_message.as_option() {
        client.download(m).await?
    } else {
        anyhow::bail!("no downloadable media");
    };
    Ok(bytes)
}

/// The CDN refused the stored reference (401/403/404/410). The library has already retried
/// with fresh media credentials by then, so the direct path itself has expired: WhatsApp
/// keeps media on its CDN for about 30 days, after that the phone has to upload it again.
pub fn is_expired(err: &anyhow::Error) -> bool {
    use whatsapp_rust::ErrorChainExt;
    matches!(err.http_status(), Some(401 | 403 | 404 | 410))
}

/// What `Media::proto` keeps of an outgoing message.
pub fn stored_proto(message: &wa::Message) -> String {
    let mut message = message.clone();
    if let Some(m) = message.image_message.as_option_mut() {
        m.jpeg_thumbnail = None;
    } else if let Some(m) = message.video_message.as_option_mut() {
        m.jpeg_thumbnail = None;
    } else if let Some(m) = message.document_message.as_option_mut() {
        m.jpeg_thumbnail = None;
    }
    encode(message)
}

/// The media key of a stored message, needed to ask the phone to upload the media again.
pub fn media_key(media: &Media) -> Option<Vec<u8>> {
    let raw = B64.decode(&media.proto).ok()?;
    let msg = codec::message_decode(&raw).ok()?;
    let key = if let Some(m) = msg.image_message.as_option() {
        m.media_key.clone()
    } else if let Some(m) = msg.video_message.as_option() {
        m.media_key.clone()
    } else if let Some(m) = msg.audio_message.as_option() {
        m.media_key.clone()
    } else if let Some(m) = msg.document_message.as_option() {
        m.media_key.clone()
    } else if let Some(m) = msg.sticker_message.as_option() {
        m.media_key.clone()
    } else {
        None
    };
    key.filter(|k| !k.is_empty())
}

/// The stored message pointed at a new direct path (after the phone uploaded it again),
/// encoded like `Media::proto`.
pub fn with_direct_path(media: &Media, direct_path: &str) -> Option<String> {
    let raw = B64.decode(&media.proto).ok()?;
    let mut msg = codec::message_decode(&raw).ok()?;
    let path = Some(direct_path.to_string());
    if let Some(m) = msg.image_message.as_option_mut() {
        (m.direct_path, m.url) = (path, None);
    } else if let Some(m) = msg.video_message.as_option_mut() {
        (m.direct_path, m.url) = (path, None);
    } else if let Some(m) = msg.audio_message.as_option_mut() {
        (m.direct_path, m.url) = (path, None);
    } else if let Some(m) = msg.document_message.as_option_mut() {
        (m.direct_path, m.url) = (path, None);
    } else {
        let m = msg.sticker_message.as_option_mut()?;
        (m.direct_path, m.url) = (path, None);
    }
    Some(encode(msg))
}

pub fn media_type(kind: MediaKind) -> whatsapp_rust::download::MediaType {
    use whatsapp_rust::download::MediaType;
    match kind {
        MediaKind::Image => MediaType::Image,
        MediaKind::Video | MediaKind::Gif => MediaType::Video,
        MediaKind::Audio | MediaKind::Voice => MediaType::Audio,
        MediaKind::Sticker => MediaType::Sticker,
        MediaKind::Document => MediaType::Document,
    }
}

/// Build the message to send after the upload finished.
pub fn build_message(o: &Outgoing, up: &UploadResponse, caption: &str) -> wa::Message {
    let caption = (!caption.is_empty()).then(|| caption.to_string());
    match o.kind {
        MediaKind::Image | MediaKind::Sticker => wa::Message {
            image_message: MessageField::some(wa::message::ImageMessage {
                url: Some(up.url.clone()),
                direct_path: Some(up.direct_path.clone()),
                media_key: Some(up.media_key.to_vec()),
                file_enc_sha256: Some(up.file_enc_sha256.to_vec()),
                file_sha256: Some(up.file_sha256.to_vec()),
                file_length: Some(up.file_length),
                media_key_timestamp: Some(up.media_key_timestamp),
                mimetype: Some(o.mime.clone()),
                width: Some(o.width),
                height: Some(o.height),
                jpeg_thumbnail: o.thumbnail.clone(),
                caption,
                ..Default::default()
            }),
            ..Default::default()
        },
        MediaKind::Video | MediaKind::Gif => wa::Message {
            video_message: MessageField::some(wa::message::VideoMessage {
                url: Some(up.url.clone()),
                direct_path: Some(up.direct_path.clone()),
                media_key: Some(up.media_key.to_vec()),
                file_enc_sha256: Some(up.file_enc_sha256.to_vec()),
                file_sha256: Some(up.file_sha256.to_vec()),
                file_length: Some(up.file_length),
                media_key_timestamp: Some(up.media_key_timestamp),
                mimetype: Some(o.mime.clone()),
                jpeg_thumbnail: o.thumbnail.clone(),
                streaming_sidecar: up.streaming_sidecar.clone(),
                caption,
                ..Default::default()
            }),
            ..Default::default()
        },
        MediaKind::Audio | MediaKind::Voice => wa::Message {
            audio_message: MessageField::some(wa::message::AudioMessage {
                url: Some(up.url.clone()),
                direct_path: Some(up.direct_path.clone()),
                media_key: Some(up.media_key.to_vec()),
                file_enc_sha256: Some(up.file_enc_sha256.to_vec()),
                file_sha256: Some(up.file_sha256.to_vec()),
                file_length: Some(up.file_length),
                media_key_timestamp: Some(up.media_key_timestamp),
                mimetype: Some(o.mime.clone()),
                ptt: Some(o.kind == MediaKind::Voice),
                seconds: (o.seconds > 0).then_some(o.seconds),
                waveform: o.waveform.clone(),
                streaming_sidecar: up.streaming_sidecar.clone(),
                ..Default::default()
            }),
            ..Default::default()
        },
        MediaKind::Document => wa::Message {
            document_message: MessageField::some(wa::message::DocumentMessage {
                url: Some(up.url.clone()),
                direct_path: Some(up.direct_path.clone()),
                media_key: Some(up.media_key.to_vec()),
                file_enc_sha256: Some(up.file_enc_sha256.to_vec()),
                file_sha256: Some(up.file_sha256.to_vec()),
                file_length: Some(up.file_length),
                media_key_timestamp: Some(up.media_key_timestamp),
                mimetype: Some(o.mime.clone()),
                file_name: Some(o.file_name.clone()),
                title: Some(o.file_name.clone()),
                caption,
                ..Default::default()
            }),
            ..Default::default()
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// After a re-upload only the location changes; the key must survive or it can't be decrypted.
    #[test]
    fn with_direct_path_keeps_the_key() {
        let image = wa::message::ImageMessage {
            media_key: Some(vec![7; 32]),
            direct_path: Some("/old".into()),
            url: Some("https://mmg.whatsapp.net/old".into()),
            ..Default::default()
        };
        let msg = wa::Message {
            image_message: image.into(),
            ..Default::default()
        };
        let media = Media {
            proto: encode(msg),
            ..serde_json::from_str(r#"{"kind":"Image","mime":"image/jpeg"}"#).unwrap()
        };

        let proto = with_direct_path(&media, "/new").unwrap();
        let fresh = codec::message_decode(&B64.decode(&proto).unwrap()).unwrap();
        let image = fresh.image_message.as_option().unwrap();
        assert_eq!(
            (image.direct_path.as_deref(), image.url.as_deref()),
            (Some("/new"), None)
        );
        assert_eq!(media_key(&Media { proto, ..media }), Some(vec![7; 32]));
    }
}
