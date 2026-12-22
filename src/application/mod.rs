//! What Xat does, without knowing how: the state the apps show and the ports (`ports`) that
//! the adapters implement.

pub mod ports;
pub mod previews;
mod state;

pub use state::{AppState, Avatar, Status};
