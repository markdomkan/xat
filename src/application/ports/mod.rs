//! What the application needs from the outside. The adapters implement these traits, and the
//! tests replace them.

mod audio;
mod channel;
mod chats;
mod files;
mod links;
mod login;

pub use audio::*;
pub use channel::*;
pub use chats::*;
pub use files::*;
pub use links::*;
pub use login::*;
