//! The list of chats, and the title of the open one.

use super::Core;
use super::filters::ChannelMark;
use crate::application::accounts::Account;
use crate::application::commands::Command;
use crate::application::ports::Features;
use crate::application::{AppState, Avatar};
use crate::domain::Chat;
use crate::texts::{TextKey, localized, localized_with};

#[derive(uniffi::Record, Clone)]
pub struct ChatItem {
    pub id: String,
    pub name: String,
    pub preview: String,
    pub last_ts: i64,
    pub unread: u32,
    pub avatar_path: Option<String>,
    pub is_group: bool,
    /// Its channel, if the list has chats of several.
    pub mark: Option<ChannelMark>,
}

/// A chat that does not exist until something is sent.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct NewChat {
    /// The one that the chat will have: open it like any other.
    pub id: String,
    pub title: String,
    pub channel_name: String,
}

#[derive(uniffi::Record, Clone, Default)]
pub struct ChatHeader {
    pub name: String,
    pub subtitle: String,
    pub avatar_path: Option<String>,
    pub is_group: bool,
    /// Files and voice messages can be sent.
    pub can_attach: bool,
}

/// The chats of an account whose name has `query`, in lower case, and when each was last active.
fn chat_items(account: &Account, query: &str, mark: Option<&ChannelMark>) -> Vec<(i64, ChatItem)> {
    let st = account.state();
    let item = |chat: &Chat| {
        let name = st.data.display_name(&chat.id);
        if !name.to_lowercase().contains(query) {
            return None;
        }
        let last = chat.messages.last();
        let item = ChatItem {
            id: account.key(&chat.id),
            preview: last.map_or_else(String::new, |m| st.data.named(m).summary()),
            last_ts: last.map_or(chat.last_ts, |m| m.ts),
            unread: chat.unread,
            avatar_path: avatar(&st, &chat.id),
            is_group: st.data.is_group(&chat.id),
            mark: mark.cloned(),
            name,
        };
        Some((chat.last_ts, item))
    };
    let chats = st.data.sorted_chats().into_iter();
    chats.filter_map(item).collect()
}

/// The path of the picture of a chat or a person, if it is here.
pub fn avatar(st: &AppState, id: &str) -> Option<String> {
    match st.avatars.get(id) {
        Some(Avatar::Path(path)) => Some(path.clone()),
        _ => None,
    }
}

pub fn header(st: &AppState, can: Features, chat: &str) -> ChatHeader {
    let name = st.data.display_name(chat);
    let is_group = st.data.is_group(chat);
    let mut subtitle = if is_group {
        localized(TextKey::Group)
    } else if st.is_online(chat) {
        localized(TextKey::Online)
    } else {
        st.data.ids.label(chat)
    };
    if subtitle == name {
        subtitle.clear();
    }
    ChatHeader {
        name,
        subtitle,
        avatar_path: avatar(st, chat),
        is_group,
        can_attach: can.attachments,
    }
}

#[uniffi::export]
impl Core {
    /// Chats sorted by recent activity, filtered by `query` (case-insensitive name match) and by
    /// channel, unless it is `None`.
    pub fn chats(&self, query: String, channel: Option<String>) -> Vec<ChatItem> {
        let query = query.to_lowercase();
        let are_mixed = channel.is_none() && self.accounts.has_several();
        let accounts = self.accounts.iter();
        let accounts = accounts.filter(|a| channel.as_deref().is_none_or(|c| c == a.channel));
        let items = |account: &Account| {
            let mark = are_mixed.then(|| account.into());
            chat_items(account, &query, mark.as_ref())
        };
        let mut chats: Vec<_> = accounts.flat_map(items).collect();
        chats.sort_by_key(|(active, _)| std::cmp::Reverse(*active));
        chats.into_iter().map(|(_, chat)| chat).collect()
    }

    /// Whether the user has an account where a chat can start with someone new.
    pub fn can_start_chats(&self) -> bool {
        let mut accounts = self.accounts.present();
        accounts.any(|account| account.features.new_chats)
    }

    /// The chats that can be started with whoever `query` names, in the same channels as `chats`.
    pub fn new_chats(&self, query: String, channel: Option<String>) -> Vec<NewChat> {
        let accounts = self.accounts.present();
        let accounts = accounts.filter(|a| channel.as_deref().is_none_or(|c| c == a.channel));
        let new_chat = |account: &Account| {
            let id = account.state().data.someone_new(&query)?;
            Some(NewChat {
                title: localized_with(TextKey::NewChatWith, id.clone()),
                id: account.key(&id),
                channel_name: account.profile.name.to_string(),
            })
        };
        accounts.filter_map(new_chat).collect()
    }

    pub fn has_unread(&self, chat: String) -> bool {
        self.find(&chat).is_some_and(|(account, id)| {
            let st = account.state();
            st.data.chats.get(id).is_some_and(|chat| chat.unread > 0)
        })
    }

    /// The channel of a chat, as `accounts` has it.
    pub fn channel_of(&self, chat: String) -> Option<String> {
        let (account, _) = self.find(&chat)?;
        Some(account.channel.to_string())
    }

    pub fn chat_header(&self, chat: String) -> ChatHeader {
        let found = self.find(&chat);
        found.map_or_else(ChatHeader::default, |(account, chat)| {
            header(&account.state(), account.features, chat)
        })
    }

    /// The user has this chat on screen: mark it as read, and follow whether its contact is online.
    pub fn open_chat(&self, chat: String) {
        self.accounts.open_chat(&chat);
    }

    /// Xat came to the front, or left it: others see the user online only while it is there.
    pub fn set_foreground(&self, foreground: bool) {
        if self.accounts.set_foreground(foreground) {
            // The app opens its chat again, so what arrived meanwhile is read now.
            (self.notify)();
        }
    }

    /// Get the picture of a chat or a person, unless it was already asked for.
    pub fn request_avatar(&self, id: String) {
        let Some((account, id)) = self.find(&id) else {
            return;
        };
        let mut st = account.state();
        if !st.avatars.contains_key(id) {
            st.avatars.insert(id.to_string(), Avatar::Loading);
            account.send(Command::FetchPicture { id: id.to_string() });
        }
    }
}
