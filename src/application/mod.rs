//! What Xat does, without knowing how: the state the apps show and the ports (`ports`) that
//! the adapters implement.

pub mod accounts;
pub mod commands;
#[cfg(test)]
pub mod contract;
#[cfg(test)]
pub mod fakes;
pub mod history;
pub mod incoming;
mod media;
pub mod mentions;
mod messages;
pub mod notifications;
pub mod opening;
pub mod ports;
pub mod presence;
pub mod previews;
pub mod reactions;
pub mod reads;
mod state;
pub mod transcription;

pub use state::{AppState, Avatar, Status, keep_saved};
