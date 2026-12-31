//! The accounts of the user, one for each channel. Each has its own chats and connection, and the
//! apps see them together.

use super::commands::{Command, Shared};
use super::ports::Features;
use super::waveforms::Waveforms;
use super::{AppState, Status, history};
use crate::texts::{TextKey, localized, localized_with};
use std::sync::MutexGuard;
use tokio::sync::mpsc::UnboundedSender;

/// How the apps show a channel to whoever chooses it.
pub struct Profile {
    pub name: &'static str,
    /// `0xRRGGBB`.
    pub color: u32,
    /// What it takes to link an account.
    pub summary: TextKey,
    pub link_title: TextKey,
    /// What the user has to do to link an account, in order.
    pub link_steps: &'static [TextKey],
    /// What logging out deletes. It has a `{}` for the name.
    pub log_out_warning: TextKey,
    /// What is left to do by hand if there is no connection when logging out.
    pub log_out_offline: TextKey,
}

impl Profile {
    /// What logging out does, to confirm it. Offline, the service can't be told.
    pub fn log_out_warning(&self, status: &Status) -> String {
        let warning = localized_with(self.log_out_warning, self.name.into());
        match status {
            Status::Disconnected(_) => format!("{warning} {}", localized(self.log_out_offline)),
            _ => warning,
        }
    }
}

pub struct Account {
    /// What tells its channel from the others, without any `/`.
    pub channel: &'static str,
    pub profile: &'static Profile,
    pub features: Features,
    pub state: Shared,
    pub waveforms: Waveforms,
    pub commands: UnboundedSender<Command>,
}

impl Account {
    pub fn state(&self) -> MutexGuard<'_, AppState> {
        self.state.lock().unwrap()
    }

    pub fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    pub fn unread(&self) -> u32 {
        self.state().data.chats.values().map(|c| c.unread).sum()
    }

    /// How the apps know a chat or a person of this account: two channels can use the same id.
    pub fn key(&self, id: &str) -> String {
        format!("{}/{id}", self.channel)
    }

    /// The user has this chat on screen: mark it as read, and ask for what it lacks.
    fn show(&self, chat: &str) {
        let mut st = self.state();
        for page in history::to_repair(&mut st, chat) {
            self.send(Command::FetchHistory {
                before: page.before,
                count: page.count,
            });
        }
        if let Some(messages) = st.read_chat(chat) {
            let chat = chat.to_string();
            self.send(Command::MarkRead { chat, messages });
        }
    }
}

pub struct Accounts(pub Vec<Account>);

impl Accounts {
    pub fn iter(&self) -> std::slice::Iter<'_, Account> {
        self.0.iter()
    }

    /// The channels where the user has an account, or may have it: Xat is still finding out.
    pub fn present(&self) -> impl Iterator<Item = &Account> {
        self.iter().filter(|a| a.state().status.may_have_account())
    }

    pub fn has_several(&self) -> bool {
        self.present().count() > 1
    }

    pub fn of_channel(&self, channel: &str) -> Option<&Account> {
        self.iter().find(|account| account.channel == channel)
    }

    /// The account of a `key`, and the id that the channel gave it.
    pub fn find<'a>(&'a self, key: &'a str) -> Option<(&'a Account, &'a str)> {
        let (channel, id) = key.split_once('/')?;
        Some((self.of_channel(channel)?, id))
    }

    /// The user has this chat on screen, and no other. Its contact is followed.
    pub fn open_chat(&self, key: &str) {
        let Some((opened, chat)) = self.find(key) else {
            return;
        };
        for account in self.iter() {
            let here = (account.channel == opened.channel).then_some(chat);
            if account.state().open_chat(here) {
                account.send(Command::FollowContact);
            }
        }
        opened.show(chat);
    }

    /// Xat came to the front, or left it. Returns whether that is a change.
    pub fn set_foreground(&self, foreground: bool) -> bool {
        let mut changed = false;
        for account in self.iter() {
            if account.state().set_foreground(foreground) {
                changed = true;
                account.send(Command::AnnouncePresence);
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logging_out_offline_says_what_is_left_to_do() {
        let profile = Profile {
            name: "Pigeons",
            color: 0,
            summary: TextKey::LinkWithPhone,
            link_title: TextKey::LinkWithPhone,
            link_steps: &[],
            log_out_warning: TextKey::LogOutWarning,
            log_out_offline: TextKey::LogOutOffline,
        };
        let connected = profile.log_out_warning(&Status::Connected);
        let offline = profile.log_out_warning(&Status::Disconnected(String::new()));
        assert!(connected.contains("Pigeons"));
        let left = localized(TextKey::LogOutOffline);
        assert_eq!(offline, format!("{connected} {left}"));
    }
}
