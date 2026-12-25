//! What the apps use, through UniFFI. They pull what they show (`chats`, `messages`, …) and the
//! core calls `CoreListener::on_change` whenever something changed. Each module has what the apps
//! see of a subject: its types and its functions.

mod accounts;
mod chats;
mod composer;
mod links;
mod media;
mod messages;
mod notifications;
mod playback;
mod reactions;
mod setup;
mod voice;

use crate::application::accounts::{Account, Accounts};
use crate::application::commands::Notify;
use crate::application::ports::{Player, Transcriber};
use crate::application::voice_notes::VoiceNotes;
use std::sync::Arc;

#[uniffi::export(callback_interface)]
pub trait CoreListener: Send + Sync {
    /// Something changed; refresh whatever is on screen. Called from a background thread.
    fn on_change(&self);
}

/// The identifiers of chats and people that the core gives are to be passed back as they are:
/// they also say which account they are from.
#[derive(uniffi::Object)]
pub struct Core {
    accounts: Accounts,
    transcriber: Option<Arc<dyn Transcriber>>,
    player: Arc<dyn Player>,
    voice: VoiceNotes,
    notify: Notify,
}

impl Core {
    /// The account of a chat or a person, and their id in its channel.
    fn find<'a>(&'a self, id: &'a str) -> Option<(&'a Account, &'a str)> {
        self.accounts.find(id)
    }
}

#[uniffi::export]
impl Core {
    #[uniffi::constructor]
    pub fn new(listener: Box<dyn CoreListener>) -> Arc<Self> {
        let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn"))
            .try_init();
        let listener: Arc<dyn CoreListener> = Arc::from(listener);
        setup::start(Arc::new(move || listener.on_change()), setup::chosen())
    }

    /// Version of Xat, the same in both apps.
    pub fn version(&self) -> String {
        env!("CARGO_PKG_VERSION").to_string()
    }

    pub fn save(&self) {
        for account in self.accounts.iter() {
            account.state().save();
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/ffi.rs"]
mod tests;
