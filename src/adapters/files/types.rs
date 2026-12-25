//! The types of files that Xat knows, by their extension and their MIME type.

use crate::domain::MediaKind::{self, Audio, Document, Image, Video};

pub const OPUS: &str = "audio/ogg; codecs=opus";
pub const JPEG: &str = "image/jpeg";
/// Anything else.
const BYTES: &str = "application/octet-stream";

/// Extension, how the file is sent and its type.
const SENT: &[(&str, MediaKind, &str)] = &[
    ("jpg", Image, JPEG),
    ("jpeg", Image, JPEG),
    ("png", Image, "image/png"),
    ("webp", Image, "image/webp"),
    ("mp4", Video, "video/mp4"),
    ("m4v", Video, "video/mp4"),
    ("mov", Video, "video/quicktime"),
    ("mp3", Audio, "audio/mpeg"),
    ("m4a", Audio, "audio/mp4"),
    ("aac", Audio, "audio/mp4"),
    ("ogg", Audio, OPUS),
    ("opus", Audio, OPUS),
    ("pdf", Document, "application/pdf"),
    ("gif", Document, "image/gif"),
    ("zip", Document, "application/zip"),
    ("txt", Document, "text/plain"),
    ("doc", Document, "application/msword"),
    (
        "docx",
        Document,
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    ),
    ("xls", Document, "application/vnd.ms-excel"),
    (
        "xlsx",
        Document,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    ),
    ("ppt", Document, "application/vnd.ms-powerpoint"),
    (
        "pptx",
        Document,
        "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    ),
];

/// Type and extension of the files that arrive.
const RECEIVED: &[(&str, &str)] = &[
    (JPEG, "jpg"),
    ("image/png", "png"),
    ("image/webp", "webp"),
    ("image/gif", "gif"),
    ("video/mp4", "mp4"),
    ("video/quicktime", "mov"),
    ("video/3gpp", "3gp"),
    ("audio/ogg", "ogg"),
    ("audio/opus", "ogg"),
    ("audio/mpeg", "mp3"),
    ("audio/mp4", "m4a"),
    ("audio/aac", "m4a"),
    ("audio/x-m4a", "m4a"),
    ("audio/wav", "wav"),
    ("audio/x-wav", "wav"),
    ("application/pdf", "pdf"),
    ("application/zip", "zip"),
    ("text/plain", "txt"),
];

/// How to send a file with this extension, and its type.
pub fn classify(extension: &str) -> (MediaKind, &'static str) {
    let extension = extension.to_lowercase();
    let known = SENT.iter().find(|(known, ..)| *known == extension);
    known.map_or((Document, BYTES), |&(_, kind, mime)| (kind, mime))
}

/// The extension of a file of this type.
pub fn extension(mime: &str) -> &'static str {
    let mime = mime.split(';').next().unwrap_or(mime).trim();
    let known = RECEIVED.iter().find(|(known, _)| *known == mime);
    known.map_or("bin", |&(_, extension)| extension)
}
