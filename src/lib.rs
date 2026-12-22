//! Xat core: WhatsApp connection, chat storage, media and voice notes.
//! Used through UniFFI by the SwiftUI app (`macos/`) and the WinUI app (`windows/`).

pub mod audio;
pub mod backend;
pub mod domain;
pub mod ffi;
pub mod media;
pub mod preview;
mod reupload;
pub mod store;

uniffi::setup_scaffolding!();
