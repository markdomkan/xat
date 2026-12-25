//! Xat core: the connection with the channels, chat storage, media and voice notes.
//! Used through UniFFI by the SwiftUI app (`macos/`) and the WinUI app (`windows/`).

mod adapters;
mod application;
mod domain;
pub mod ffi;
mod news;
pub mod texts;

#[cfg(test)]
#[path = "../tests/support/mod.rs"]
mod testing;

uniffi::setup_scaffolding!();
