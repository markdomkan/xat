//! WaChat core: WhatsApp connection, chat storage, media and voice notes.
//! Used by the egui app (`src/main.rs`) and, through UniFFI, by the SwiftUI app (`macos/`).

pub mod audio;
pub mod backend;
pub mod ffi;
pub mod media;
pub mod store;

uniffi::setup_scaffolding!();
