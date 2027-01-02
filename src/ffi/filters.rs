//! Seeing the chats of all the channels together, or of only one.

use super::Core;
use crate::application::accounts::Account;
use crate::texts::{TextKey, localized};

/// One of the ways to filter the chats by channel.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct ChannelFilter {
    /// Pass it back to `chats`. `None` for all of them.
    pub channel: Option<String>,
    pub name: String,
    /// The one of the channel, as `0xRRGGBB`.
    pub color: Option<u32>,
    /// Chats with something unread.
    pub unread_chats: u32,
}

/// What tells apart the chats of each channel when they are together.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct ChannelMark {
    pub name: String,
    /// `0xRRGGBB`.
    pub color: u32,
}

impl From<&Account> for ChannelMark {
    fn from(account: &Account) -> Self {
        Self {
            name: account.profile.name.to_string(),
            color: account.profile.color,
        }
    }
}

#[uniffi::export]
impl Core {
    /// Chats with something unread, in all the channels.
    pub fn unread_chats(&self) -> u32 {
        self.accounts.iter().map(Account::unread_chats).sum()
    }

    /// Empty unless the user has accounts in several channels: there is nothing to choose.
    pub fn channel_filters(&self) -> Vec<ChannelFilter> {
        if !self.accounts.has_several() {
            return Vec::new();
        }
        let all = ChannelFilter {
            channel: None,
            name: localized(TextKey::AllChannels),
            color: None,
            unread_chats: self.unread_chats(),
        };
        let one = |account: &Account| ChannelFilter {
            channel: Some(account.channel.to_string()),
            name: account.profile.name.to_string(),
            color: Some(account.profile.color),
            unread_chats: account.unread_chats(),
        };
        let each = self.accounts.present().map(one);
        std::iter::once(all).chain(each).collect()
    }
}
