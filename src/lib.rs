//! Xat core: WhatsApp connection, chat storage, media and voice notes.
//! Used through UniFFI by the SwiftUI app (`macos/`) and the WinUI app (`windows/`).

mod adapters;
mod application;
mod backend;
mod domain;
pub mod ffi;

uniffi::setup_scaffolding!();
