//! Getting ready a file that the user sends.

use super::types::{self, JPEG};
use crate::adapters::images::jpeg;
use crate::application::ports::OutgoingFile;
use crate::domain::MediaKind;
use image::DynamicImage;
use image::imageops::FilterType;
use std::path::Path;
use std::process::Command;

/// Longest side of the photos, as other apps send them.
const MAX_SIDE: u32 = 2560;
const PHOTO_QUALITY: u8 = 85;
const THUMBNAIL_SIDE: u32 = 100;
const THUMBNAIL_QUALITY: u8 = 60;

/// Photos become a JPEG with a thumbnail, and the big ones are scaled down.
pub fn prepare(path: &Path) -> anyhow::Result<OutgoingFile> {
    let extension = path.extension().unwrap_or_default().to_string_lossy();
    let (kind, mime) = types::classify(&extension);
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
    let file = OutgoingFile {
        source: Some(path.to_path_buf()),
        kind,
        mime: mime.into(),
        data: std::fs::read(path)?,
        file_name: name.unwrap_or_else(|| "file".into()),
        width: 0,
        height: 0,
        seconds: 0,
        thumbnail: None,
        waveform: None,
    };
    match kind {
        MediaKind::Image => prepare_photo(file),
        MediaKind::Video => Ok(OutgoingFile {
            thumbnail: video_thumbnail(path),
            ..file
        }),
        _ => Ok(file),
    }
}

fn prepare_photo(file: OutgoingFile) -> anyhow::Result<OutgoingFile> {
    // Whatever its name says, it is not a photo.
    let Ok(photo) = image::load_from_memory(&file.data) else {
        return Ok(OutgoingFile {
            kind: MediaKind::Document,
            ..file
        });
    };
    let too_big = photo.width().max(photo.height()) > MAX_SIDE;
    let photo = if too_big {
        photo.resize(MAX_SIDE, MAX_SIDE, FilterType::Lanczos3)
    } else {
        photo
    };
    let data = if too_big || file.mime != JPEG {
        jpeg(&photo, PHOTO_QUALITY)?
    } else {
        file.data
    };
    Ok(OutgoingFile {
        mime: JPEG.into(),
        data,
        width: photo.width(),
        height: photo.height(),
        thumbnail: Some(thumbnail(&photo)?),
        ..file
    })
}

fn thumbnail(photo: &DynamicImage) -> anyhow::Result<Vec<u8>> {
    let small = photo.thumbnail(THUMBNAIL_SIDE, THUMBNAIL_SIDE);
    jpeg(&small, THUMBNAIL_QUALITY)
}

/// Best effort: a frame taken with ffmpeg, if it happens to be installed.
fn video_thumbnail(path: &Path) -> Option<Vec<u8>> {
    let mut ffmpeg = Command::new("ffmpeg");
    ffmpeg
        .args(["-loglevel", "error", "-ss", "0.5", "-i"])
        .arg(path)
        .args(["-frames:v", "1", "-vf", "scale=100:-2"])
        .args(["-f", "image2", "-c:v", "mjpeg", "-"]);
    hide_window(&mut ffmpeg);
    let output = ffmpeg.output().ok()?;
    (output.status.success() && !output.stdout.is_empty()).then_some(output.stdout)
}

/// Windows would show a console for a moment.
#[cfg(windows)]
fn hide_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn hide_window(_: &mut Command) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_big_photo_is_sent_reduced_with_its_real_size() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("big.jpg");
        image::RgbImage::new(3000, 1500).save(&path).unwrap();
        let o = prepare(&path).unwrap();
        let sent = image::load_from_memory(&o.data).unwrap();
        assert_eq!((sent.width(), sent.height()), (2560, 1280));
        assert_eq!((o.width, o.height), (2560, 1280));
    }

    #[test]
    fn a_small_photo_is_sent_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("small.jpg");
        image::RgbImage::new(300, 200).save(&path).unwrap();
        let o = prepare(&path).unwrap();
        assert_eq!(o.data, std::fs::read(&path).unwrap());
        assert_eq!((o.width, o.height), (300, 200));
    }

    #[test]
    fn a_file_with_an_image_name_goes_as_a_document() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("fake.png");
        std::fs::write(&path, b"not an image").unwrap();
        assert_eq!(prepare(&path).unwrap().kind, MediaKind::Document);
    }
}
