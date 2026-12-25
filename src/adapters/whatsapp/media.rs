//! The files of the messages: what arrives (here), what is kept to download them later
//! (`source`) and what we send (`outgoing`).

mod outgoing;
mod source;

use crate::adapters::storage::{Folder, safe_name};
use crate::domain::{Media, MediaKind};
use whatsapp_rust::prelude::*;

pub use outgoing::{build_message, media_type};
pub use source::{Source, waveform};

/// Keeps the small pictures that come inside the messages.
#[derive(Clone)]
pub struct Thumbnails(pub Folder);

impl Thumbnails {
    /// Returns the path, if there is a picture.
    pub fn save(&self, id: &str, picture: Option<&[u8]>, extension: &str) -> Option<String> {
        let picture = picture.filter(|p| !p.is_empty())?;
        let name = format!("{}.thumb.{extension}", safe_name(id));
        let path = self.0.media().join(name);
        if !path.exists() {
            std::fs::write(&path, picture).ok()?;
        }
        Some(path.to_string_lossy().into_owned())
    }
}

/// The media of a message and its caption, if it carries media.
pub fn extract(
    message: &wa::Message,
    id: &str,
    thumbnails: &Thumbnails,
) -> Option<(Media, String)> {
    let base = message.get_base_message();
    let (media, caption) = picture(base)
        .or_else(|| sound(base))
        .or_else(|| file(base))?;
    let media = Media {
        source: Source::of(base).encode(),
        thumb: thumbnail(base).and_then(|(bytes, kind)| thumbnails.save(id, Some(bytes), kind)),
        ..media
    };
    Some((media, caption))
}

/// The small picture of a message, and its extension.
fn thumbnail(base: &wa::Message) -> Option<(&[u8], &'static str)> {
    let image = base.image_message.as_option();
    let video = base.video_message.as_option();
    let document = base.document_message.as_option();
    let sticker = base.sticker_message.as_option();
    let jpeg = image
        .and_then(|m| m.jpeg_thumbnail.as_deref())
        .or_else(|| video?.jpeg_thumbnail.as_deref())
        .or_else(|| document?.jpeg_thumbnail.as_deref());
    let png = || sticker?.png_thumbnail.as_deref();
    jpeg.map(|bytes| (bytes, "jpg"))
        .or_else(|| Some((png()?, "png")))
}

/// A photo, a video or a sticker.
fn picture(base: &wa::Message) -> Option<(Media, String)> {
    if let Some(m) = base.image_message.as_option() {
        let media = Media {
            size: m.file_length.unwrap_or(0),
            width: m.width.unwrap_or(0),
            height: m.height.unwrap_or(0),
            ..described(MediaKind::Image, m.mimetype.as_deref(), "image/jpeg")
        };
        return Some((media, m.caption.clone().unwrap_or_default()));
    }
    if let Some(m) = base.video_message.as_option() {
        let is_gif = m.gif_playback.unwrap_or(false);
        let kind = if is_gif {
            MediaKind::Gif
        } else {
            MediaKind::Video
        };
        let media = Media {
            size: m.file_length.unwrap_or(0),
            width: m.width.unwrap_or(0),
            height: m.height.unwrap_or(0),
            seconds: m.seconds.unwrap_or(0),
            ..described(kind, m.mimetype.as_deref(), "video/mp4")
        };
        return Some((media, m.caption.clone().unwrap_or_default()));
    }
    let m = base.sticker_message.as_option()?;
    let media = Media {
        size: m.file_length.unwrap_or(0),
        width: m.width.unwrap_or(0),
        height: m.height.unwrap_or(0),
        ..described(MediaKind::Sticker, m.mimetype.as_deref(), "image/webp")
    };
    Some((media, String::new()))
}

fn sound(base: &wa::Message) -> Option<(Media, String)> {
    let m = base.audio_message.as_option()?;
    let is_voice = m.ptt.unwrap_or(false);
    let kind = if is_voice {
        MediaKind::Voice
    } else {
        MediaKind::Audio
    };
    let media = Media {
        size: m.file_length.unwrap_or(0),
        seconds: m.seconds.unwrap_or(0),
        ..described(kind, m.mimetype.as_deref(), "audio/ogg")
    };
    Some((media, String::new()))
}

fn file(base: &wa::Message) -> Option<(Media, String)> {
    let m = base.document_message.as_option()?;
    let media = Media {
        file_name: m.file_name.clone().or_else(|| m.title.clone()),
        size: m.file_length.unwrap_or(0),
        ..described(
            MediaKind::Document,
            m.mimetype.as_deref(),
            "application/octet-stream",
        )
    };
    Some((media, m.caption.clone().unwrap_or_default()))
}

fn described(kind: MediaKind, mime: Option<&str>, usual: &str) -> Media {
    Media::new(kind, mime.unwrap_or(usual))
}

/// The CDN refused the stored reference (401/403/404/410). The library has already retried
/// with fresh media credentials by then, so the direct path itself has expired: WhatsApp
/// keeps media on its CDN for about 30 days, after that the phone has to upload it again.
pub fn is_expired(err: &anyhow::Error) -> bool {
    use whatsapp_rust::ErrorChainExt;
    matches!(err.http_status(), Some(401 | 403 | 404 | 410))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::MediaKind;

    /// After a re-upload only the location changes; the key must survive or it can't be decrypted.
    #[test]
    fn media_in_another_place_keeps_its_key() {
        let image = wa::message::ImageMessage {
            media_key: Some(vec![7; 32]),
            direct_path: Some("/old".into()),
            url: Some("https://mmg.whatsapp.net/old".into()),
            ..Default::default()
        };
        let message = wa::Message {
            image_message: image.into(),
            ..Default::default()
        };
        let source = Source::of(&message).moved_to("/new".into()).encode();
        let media = Media {
            source,
            ..Media::new(MediaKind::Image, "image/jpeg")
        };
        let moved = Source::read(&media).unwrap();
        assert_eq!(moved.media_key(), Some(vec![7; 32]));
        let message = moved.into_quotable(None);
        let image = message.image_message.as_option().unwrap();
        assert_eq!(
            (image.direct_path.as_deref(), image.url.as_deref()),
            (Some("/new"), None)
        );
    }
}
