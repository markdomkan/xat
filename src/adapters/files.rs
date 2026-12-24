//! The files of the messages: reading what the user sends and keeping what arrives.

use super::audio;
use super::storage::{Folder, safe_name};
use crate::application::ports::{FileError, MediaFiles, Outgoing, SavedPicture};
use crate::domain::{Media, MediaKind};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long a profile picture is used before asking for it again.
const PICTURE_AGE: Duration = Duration::from_secs(3 * 24 * 3600);

/// The folder of a channel on this computer.
pub struct DiskFiles(pub Folder);

impl MediaFiles for DiskFiles {
    fn prepare(&self, path: &Path) -> Result<Outgoing, FileError> {
        prepare_file(path).map_err(|e| FileError(e.to_string()))
    }

    fn encode_voice(&self, samples: &[f32], rate: u32) -> Result<Outgoing, FileError> {
        let (data, seconds, waveform) =
            audio::encode_voice(samples, rate).map_err(|e| FileError(e.to_string()))?;
        Ok(Outgoing {
            source: None,
            kind: MediaKind::Voice,
            mime: "audio/ogg; codecs=opus".into(),
            data,
            file_name: "voice.ogg".into(),
            width: 0,
            height: 0,
            seconds,
            thumbnail: None,
            waveform: Some(waveform),
        })
    }

    fn save(&self, id: &str, media: &Media, data: &[u8]) -> Result<String, FileError> {
        write(&self.0.media().join(file_name(id, media)), data)
    }

    fn save_thumbnail(&self, id: &str, jpeg: &[u8]) -> Result<String, FileError> {
        write(
            &self.0.media().join(format!("{}.thumb.jpg", safe_name(id))),
            jpeg,
        )
    }

    fn picture(&self, jid: &str) -> SavedPicture {
        let path = self.picture_path(jid);
        if is_recent(&path) {
            SavedPicture::Recent(path.to_string_lossy().into_owned())
        } else if is_recent(&self.no_picture_mark(jid)) {
            SavedPicture::NoPicture
        } else if path.exists() {
            SavedPicture::Old(path.to_string_lossy().into_owned())
        } else {
            SavedPicture::Unknown
        }
    }

    fn save_picture(&self, jid: &str, jpeg: Option<&[u8]>) -> Result<Option<String>, FileError> {
        match jpeg {
            Some(jpeg) => {
                let path = write(&self.picture_path(jid), jpeg)?;
                let _ = std::fs::remove_file(self.no_picture_mark(jid));
                Ok(Some(path))
            }
            None => {
                write(&self.no_picture_mark(jid), b"")?;
                Ok(None)
            }
        }
    }

    fn forget_picture(&self, jid: &str) {
        let _ = std::fs::remove_file(self.picture_path(jid));
        let _ = std::fs::remove_file(self.no_picture_mark(jid));
    }
}

fn write(path: &Path, data: &[u8]) -> Result<String, FileError> {
    std::fs::write(path, data).map_err(|e| FileError(e.to_string()))?;
    Ok(path.to_string_lossy().into_owned())
}

impl DiskFiles {
    fn picture_path(&self, jid: &str) -> PathBuf {
        let name = format!("{}.jpg", safe_name(jid));
        self.0.pictures().join(name)
    }

    /// An empty file that remembers that this person has no picture.
    fn no_picture_mark(&self, jid: &str) -> PathBuf {
        self.picture_path(jid).with_extension("none")
    }
}

fn is_recent(path: &Path) -> bool {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .is_ok_and(|t| t.elapsed().unwrap_or_default() < PICTURE_AGE)
}

fn file_name(msg_id: &str, media: &Media) -> String {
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
    format!("{stem}.{ext}")
}

fn ext_for_mime(mime: &str) -> &'static str {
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
fn classify(path: &Path) -> (MediaKind, String) {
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

/// Read a file and prepare it for sending (images are normalised to JPEG and
/// get a thumbnail; big images are scaled down like WhatsApp does).
fn prepare_file(path: &Path) -> anyhow::Result<Outgoing> {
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

#[cfg(test)]
mod tests {
    use super::*;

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
