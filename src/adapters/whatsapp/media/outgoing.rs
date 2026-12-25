//! The messages that carry the files that the user sends.

use crate::application::ports::OutgoingFile;
use crate::domain::MediaKind;
use wa::message::{AudioMessage, DocumentMessage, ImageMessage, VideoMessage};
use whatsapp_rust::download::MediaType;
use whatsapp_rust::prelude::*;
use whatsapp_rust::upload::UploadResponse;

/// The fields that say where the file was uploaded are the same in every kind of message.
macro_rules! uploaded {
    ($message:ident, $upload:expr, $file:expr, { $($field:ident: $value:expr),* $(,)? }) => {
        MessageField::some($message {
            url: Some($upload.url.clone()),
            direct_path: Some($upload.direct_path.clone()),
            media_key: Some($upload.media_key.to_vec()),
            file_enc_sha256: Some($upload.file_enc_sha256.to_vec()),
            file_sha256: Some($upload.file_sha256.to_vec()),
            file_length: Some($upload.file_length),
            media_key_timestamp: Some($upload.media_key_timestamp),
            mimetype: Some($file.mime.clone()),
            $($field: $value,)*
            ..Default::default()
        })
    };
}

pub fn media_type(kind: MediaKind) -> MediaType {
    match kind {
        MediaKind::Image => MediaType::Image,
        MediaKind::Video | MediaKind::Gif => MediaType::Video,
        MediaKind::Audio | MediaKind::Voice => MediaType::Audio,
        MediaKind::Sticker => MediaType::Sticker,
        MediaKind::Document => MediaType::Document,
    }
}

/// The message to send once its file is uploaded.
pub fn build_message(file: &OutgoingFile, upload: &UploadResponse, caption: &str) -> wa::Message {
    let caption = Some(caption.to_string()).filter(|c| !c.is_empty());
    let mut message = wa::Message::default();
    match file.kind {
        MediaKind::Image | MediaKind::Sticker => {
            message.image_message = uploaded!(ImageMessage, upload, file, {
                width: Some(file.width),
                height: Some(file.height),
                jpeg_thumbnail: file.thumbnail.clone(),
                caption: caption,
            });
        }
        MediaKind::Video | MediaKind::Gif => {
            message.video_message = uploaded!(VideoMessage, upload, file, {
                jpeg_thumbnail: file.thumbnail.clone(),
                streaming_sidecar: upload.streaming_sidecar.clone(),
                caption: caption,
            });
        }
        MediaKind::Audio | MediaKind::Voice => {
            message.audio_message = uploaded!(AudioMessage, upload, file, {
                ptt: Some(file.kind == MediaKind::Voice),
                seconds: Some(file.seconds).filter(|&s| s > 0),
                waveform: file.waveform.clone(),
                streaming_sidecar: upload.streaming_sidecar.clone(),
            });
        }
        MediaKind::Document => {
            message.document_message = uploaded!(DocumentMessage, upload, file, {
                file_name: Some(file.file_name.clone()),
                title: Some(file.file_name.clone()),
                caption: caption,
            });
        }
    }
    message
}
