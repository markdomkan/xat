//! The accounts of the user, one for each channel. Each has its own chats and connection, and the
//! apps see them together.

use super::AppState;
use super::commands::{Command, Shared};
use super::ports::Features;
use std::sync::MutexGuard;
use tokio::sync::mpsc::UnboundedSender;

pub struct Account {
    /// The name of its channel, without any `/`.
    pub channel: &'static str,
    pub features: Features,
    pub state: Shared,
    pub commands: UnboundedSender<Command>,
}

impl Account {
    pub fn state(&self) -> MutexGuard<'_, AppState> {
        self.state.lock().unwrap()
    }

    pub fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    /// How the apps know a chat or a person of this account: two channels can use the same id.
    pub fn key(&self, id: &str) -> String {
        format!("{}/{id}", self.channel)
    }
}

/// The account of a `key`, and the id that the channel gave it.
pub fn find<'a>(accounts: &'a [Account], key: &'a str) -> Option<(&'a Account, &'a str)> {
    let (channel, id) = key.split_once('/')?;
    let account = accounts.iter().find(|a| a.channel == channel)?;
    Some((account, id))
}
