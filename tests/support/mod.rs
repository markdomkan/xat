//! What the unit tests share: invented people, stand-ins for the adapters and what every channel
//! has to do. It is outside `src`, and `src/lib.rs` includes it only when it compiles the tests.

mod adapters;
mod channel;
pub mod chat_server;
pub mod contract;
mod news;
mod people;

pub use adapters::*;
pub use channel::*;
pub use news::*;
pub use people::*;
