//! How Xat talks to the outside: the disk, web pages, the sound devices and the channels.

pub mod audio;
pub mod chats_db;
pub mod files;
mod images;
#[cfg(debug_assertions)]
pub mod own_chat;
#[cfg(debug_assertions)]
pub mod simulated;
pub mod storage;
pub mod web;
pub mod whatsapp;
#[cfg(not(all(windows, target_arch = "aarch64")))]
mod whisper;

#[cfg(not(all(windows, target_arch = "aarch64")))]
pub use whisper::transcriber;

/// Whisper does not build there (see `Cargo.toml`).
#[cfg(all(windows, target_arch = "aarch64"))]
pub fn transcriber() -> Option<std::sync::Arc<dyn crate::application::ports::Transcriber>> {
    None
}
