//! Media helpers: extracting media metadata from incoming messages, persisting
//! what is needed to download it later, and building outgoing media messages.

use crate::domain::{Media, MediaKind};
use crate::store::{media_dir, safe_name};
use base64::Engine;
use std::path::{Path, PathBuf};
use whatsapp_rust::prelude::*;
use whatsapp_rust::upload::UploadResponse;
use whatsapp_rust::waproto::codec;

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

pub fn write_thumb(msg_id: &str, bytes: &Option<Vec<u8>>, ext: &str) -> Option<String> {
    let bytes = bytes.as_ref().filter(|b| !b.is_empty())?;
    let path = media_dir().join(format!("{}.thumb.{ext}", safe_name(msg_id)));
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
pub async fn download(client: &Client, msg_id: &str, media: &Media) -> anyhow::Result<String> {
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
    let path = local_path(msg_id, media);
    std::fs::write(&path, bytes)?;
    Ok(path.to_string_lossy().into_owned())
}

/// The CDN refused the stored reference (401/403/404/410). The library has already retried
/// with fresh media credentials by then, so the direct path itself has expired: WhatsApp
/// keeps media on its CDN for about 30 days, after that the phone has to upload it again.
pub fn is_expired(err: &anyhow::Error) -> bool {
    use whatsapp_rust::ErrorChainExt;
    matches!(err.http_status(), Some(401 | 403 | 404 | 410))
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

pub fn local_path(msg_id: &str, media: &Media) -> PathBuf {
    let ext = media
        .file_name
        .as_deref()
        .and_then(|n| Path::new(n).extension())
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_else(|| ext_for_mime(&media.mime).to_string());
    let stem = match &media.file_name {
        // Keep the original document name so "open with" apps show something sensible.
        Some(name) => format!(
            "{}-{}",
            safe_name(msg_id),
            safe_name(
                Path::new(name)
                    .file_stem()
                    .map(|s| s.to_string_lossy())
                    .unwrap_or_default()
                    .as_ref()
            )
        ),
        None => safe_name(msg_id),
    };
    media_dir().join(format!("{stem}.{ext}"))
}

pub fn ext_for_mime(mime: &str) -> &'static str {
    let m = mime.split(';').next().unwrap_or(mime).trim();
    match m {
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/webp" => "webp",
        "image/gif" => "gif",
        "video/mp4" => "mp4",
        "video/quicktime" => "mov",
        "video/3gpp" => "3gp",
        "audio/ogg" | "audio/opus" => "ogg",
        "audio/mpeg" => "mp3",
        "audio/mp4" | "audio/aac" | "audio/x-m4a" => "m4a",
        "audio/wav" | "audio/x-wav" => "wav",
        "application/pdf" => "pdf",
        "application/zip" => "zip",
        "text/plain" => "txt",
        _ => "bin",
    }
}

/// Decide how to send a file based on its extension.
pub fn classify(path: &Path) -> (MediaKind, String) {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let (kind, mime) = match ext.as_str() {
        "jpg" | "jpeg" => (MediaKind::Image, "image/jpeg"),
        "png" => (MediaKind::Image, "image/png"),
        "webp" => (MediaKind::Image, "image/webp"),
        "mp4" | "m4v" => (MediaKind::Video, "video/mp4"),
        "mov" => (MediaKind::Video, "video/quicktime"),
        "mp3" => (MediaKind::Audio, "audio/mpeg"),
        "m4a" | "aac" => (MediaKind::Audio, "audio/mp4"),
        "ogg" | "opus" => (MediaKind::Audio, "audio/ogg; codecs=opus"),
        "pdf" => (MediaKind::Document, "application/pdf"),
        "gif" => (MediaKind::Document, "image/gif"),
        "zip" => (MediaKind::Document, "application/zip"),
        "txt" => (MediaKind::Document, "text/plain"),
        "doc" => (MediaKind::Document, "application/msword"),
        "docx" => (
            MediaKind::Document,
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        ),
        "xls" => (MediaKind::Document, "application/vnd.ms-excel"),
        "xlsx" => (
            MediaKind::Document,
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        ),
        "ppt" => (MediaKind::Document, "application/vnd.ms-powerpoint"),
        "pptx" => (
            MediaKind::Document,
            "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        ),
        _ => (MediaKind::Document, "application/octet-stream"),
    };
    (kind, mime.to_string())
}

/// Prepared outgoing file: bytes to upload plus what we know about it.
pub struct Outgoing {
    /// The user's file, shown if the local copy can't be written.
    pub source: Option<PathBuf>,
    pub kind: MediaKind,
    pub mime: String,
    pub data: Vec<u8>,
    pub file_name: String,
    pub width: u32,
    pub height: u32,
    pub seconds: u32,
    pub thumbnail: Option<Vec<u8>>,
    pub waveform: Option<Vec<u8>>,
}

/// Read a file and prepare it for sending (images are normalised to JPEG and
/// get a thumbnail; big images are scaled down like WhatsApp does).
pub fn prepare_file(path: &Path) -> anyhow::Result<Outgoing> {
    let (mut kind, mut mime) = classify(path);
    let mut data = std::fs::read(path)?;
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".into());
    let (mut width, mut height, mut thumbnail) = (0, 0, None);

    if kind == MediaKind::Image {
        match image::load_from_memory(&data) {
            Ok(img) => {
                let too_big = img.width().max(img.height()) > 2560;
                let img = if too_big {
                    img.resize(2560, 2560, image::imageops::FilterType::Lanczos3)
                } else {
                    img
                };
                width = img.width();
                height = img.height();
                if mime != "image/jpeg" || too_big {
                    data = to_jpeg(&img, 85)?;
                    mime = "image/jpeg".into();
                }
                thumbnail = Some(to_jpeg(&img.thumbnail(100, 100), 60)?);
            }
            Err(_) => kind = MediaKind::Document,
        }
    }
    if kind == MediaKind::Video {
        thumbnail = video_thumbnail(path);
    }
    Ok(Outgoing {
        source: Some(path.to_path_buf()),
        kind,
        mime,
        data,
        file_name,
        width,
        height,
        seconds: 0,
        thumbnail,
        waveform: None,
    })
}

fn to_jpeg(img: &image::DynamicImage, quality: u8) -> anyhow::Result<Vec<u8>> {
    let mut out = Vec::new();
    let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality);
    img.to_rgb8().write_with_encoder(enc)?;
    Ok(out)
}

/// Best effort: grab a frame with ffmpeg if it happens to be installed.
fn video_thumbnail(path: &Path) -> Option<Vec<u8>> {
    let mut cmd = std::process::Command::new("ffmpeg");
    cmd.args(["-loglevel", "error", "-ss", "0.5", "-i"])
        .arg(path)
        .args([
            "-frames:v",
            "1",
            "-vf",
            "scale=100:-2",
            "-f",
            "image2",
            "-c:v",
            "mjpeg",
            "-",
        ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd.output().ok()?;
    (out.status.success() && !out.stdout.is_empty()).then_some(out.stdout)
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

pub fn human_size(bytes: u64) -> String {
    let b = bytes as f64;
    if b >= 1024.0 * 1024.0 {
        format!("{:.1} MB", b / 1024.0 / 1024.0)
    } else if b >= 1024.0 {
        format!("{:.0} KB", b / 1024.0)
    } else {
        format!("{bytes} B")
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

    #[test]
    fn a_big_photo_is_sent_reduced_with_its_real_size() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("big.jpg");
        image::RgbImage::new(3000, 1500).save(&path).unwrap();
        let o = prepare_file(&path).unwrap();
        let sent = image::load_from_memory(&o.data).unwrap();
        assert_eq!((sent.width(), sent.height()), (2560, 1280));
        assert_eq!((o.width, o.height), (2560, 1280));
    }

    #[test]
    fn a_small_photo_is_sent_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("small.jpg");
        image::RgbImage::new(300, 200).save(&path).unwrap();
        let o = prepare_file(&path).unwrap();
        assert_eq!(o.data, std::fs::read(&path).unwrap());
        assert_eq!((o.width, o.height), (300, 200));
    }

    #[test]
    fn a_file_with_an_image_name_goes_as_a_document() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("fake.png");
        std::fs::write(&path, b"not an image").unwrap();
        assert_eq!(prepare_file(&path).unwrap().kind, MediaKind::Document);
    }
}
