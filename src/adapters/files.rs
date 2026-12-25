//! The files of the messages: reading what the user sends and keeping what arrives.

mod outgoing;
mod types;

use super::audio;
use super::storage::{Folder, safe_name};
use crate::application::ports::{FileError, MediaFiles, OutgoingFile, SavedPicture};
use crate::domain::{Media, MediaKind, Recording};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long a profile picture is used before asking for it again.
const PICTURE_AGE: Duration = Duration::from_secs(3 * 24 * 3600);

/// The folder of a channel on this computer.
pub struct DiskFiles(pub Folder);

impl MediaFiles for DiskFiles {
    fn prepare(&self, path: &Path) -> Result<OutgoingFile, FileError> {
        outgoing::prepare(path).map_err(|e| FileError(e.to_string()))
    }

    fn encode_voice(&self, recording: &Recording) -> Result<OutgoingFile, FileError> {
        let voice = audio::encode_voice(recording).map_err(|e| FileError(e.to_string()))?;
        Ok(OutgoingFile {
            source: None,
            kind: MediaKind::Voice,
            mime: types::OPUS.into(),
            data: voice.file,
            file_name: "voice.ogg".into(),
            width: 0,
            height: 0,
            seconds: voice.seconds,
            thumbnail: None,
            waveform: Some(voice.waveform),
        })
    }

    fn save(&self, id: &str, media: &Media, data: &[u8]) -> Result<String, FileError> {
        write(&self.0.media().join(file_name(id, media)), data)
    }

    fn save_thumbnail(&self, id: &str, jpeg: &[u8]) -> Result<String, FileError> {
        let name = format!("{}.thumb.jpg", safe_name(id));
        write(&self.0.media().join(name), jpeg)
    }

    fn picture(&self, id: &str) -> SavedPicture {
        let path = self.picture_path(id);
        if is_recent(&path) {
            SavedPicture::Recent(path.to_string_lossy().into_owned())
        } else if is_recent(&self.no_picture_mark(id)) {
            SavedPicture::NoPicture
        } else if path.exists() {
            SavedPicture::Old(path.to_string_lossy().into_owned())
        } else {
            SavedPicture::Unknown
        }
    }

    fn save_picture(&self, id: &str, jpeg: Option<&[u8]>) -> Result<Option<String>, FileError> {
        let Some(jpeg) = jpeg else {
            write(&self.no_picture_mark(id), b"")?;
            return Ok(None);
        };
        let path = write(&self.picture_path(id), jpeg)?;
        let _ = std::fs::remove_file(self.no_picture_mark(id));
        Ok(Some(path))
    }

    fn forget_picture(&self, id: &str) {
        let _ = std::fs::remove_file(self.picture_path(id));
        let _ = std::fs::remove_file(self.no_picture_mark(id));
    }
}

impl DiskFiles {
    fn picture_path(&self, id: &str) -> PathBuf {
        self.0.pictures().join(format!("{}.jpg", safe_name(id)))
    }

    /// An empty file that remembers that this person has no picture.
    fn no_picture_mark(&self, id: &str) -> PathBuf {
        self.picture_path(id).with_extension("none")
    }
}

fn write(path: &Path, data: &[u8]) -> Result<String, FileError> {
    std::fs::write(path, data).map_err(|e| FileError(e.to_string()))?;
    Ok(path.to_string_lossy().into_owned())
}

fn is_recent(path: &Path) -> bool {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .is_ok_and(|t| t.elapsed().unwrap_or_default() < PICTURE_AGE)
}

/// Documents keep their name, so the apps that open them show something sensible.
fn file_name(id: &str, media: &Media) -> String {
    let original = media.file_name.as_deref().map(Path::new);
    let extension = original
        .and_then(Path::extension)
        .map_or(types::extension(&media.mime).into(), |e| {
            e.to_string_lossy()
        });
    let id = safe_name(id);
    match original {
        Some(name) => {
            let stem = name.file_stem().unwrap_or_default().to_string_lossy();
            format!("{id}-{}.{extension}", safe_name(&stem))
        }
        None => format!("{id}.{extension}"),
    }
}
