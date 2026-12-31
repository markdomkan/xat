//! What Xat does, without knowing how: the state the apps show and the ports (`ports`) that
//! the adapters implement.

pub mod accounts;
pub mod attention;
mod clock;
pub mod commands;
pub mod connection;
pub mod history;
pub mod incoming;
pub mod login;
pub mod media;
pub mod mentions;
pub mod messages;
pub mod notifications;
pub mod opening;
pub mod ports;
pub mod presence;
pub mod previews;
pub mod reactions;
pub mod reads;
mod saving;
mod state;
pub mod transcription;
pub mod voice_notes;
pub mod waveforms;

pub use connection::Status;
pub use saving::keep_saved;
pub use state::{AppState, Avatar};
