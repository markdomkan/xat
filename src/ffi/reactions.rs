//! Reactions, and the emojis to choose from.

use super::XatCore;
use crate::application::AppState;
use crate::application::commands::Command;
use crate::application::reactions;
use crate::domain::{Message, QUICK_REACTIONS, emoji_sections, group_reactions};
use crate::texts::{TextKey, localized};

/// The people who reacted to a message with the same emoji.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct ReactionItem {
    pub emoji: String,
    /// We are one of them.
    pub mine: bool,
    /// "You" for us.
    pub names: Vec<String>,
}

/// A section of the list of emojis.
#[derive(uniffi::Record, Clone)]
pub struct EmojiGroup {
    pub name: String,
    pub emojis: Vec<EmojiItem>,
}

#[derive(uniffi::Record, Clone)]
pub struct EmojiItem {
    pub emoji: String,
    pub name: String,
}

pub fn reaction_items(st: &AppState, message: &Message) -> Vec<ReactionItem> {
    let name = |person: &Option<&str>| match person {
        Some(id) => st.data.display_name(&st.data.people.canonical(id)),
        None => localized(TextKey::You),
    };
    group_reactions(&message.reactions)
        .iter()
        .map(|group| ReactionItem {
            emoji: group.emoji.to_string(),
            mine: group.people.contains(&None),
            names: group.people.iter().map(name).collect(),
        })
        .collect()
}

#[uniffi::export]
impl XatCore {
    /// React to a message, or remove our reaction if it already is that emoji.
    pub fn toggle_reaction(&self, chat: String, id: String, emoji: String) {
        if let Some((account, chat)) = self.find(&chat)
            && reactions::toggle(&mut account.state(), chat, &id, &emoji)
        {
            let chat = chat.to_string();
            account.send(Command::React { chat, id });
            (self.notify)();
        }
    }

    /// The emojis to offer first.
    pub fn quick_reactions(&self) -> Vec<String> {
        QUICK_REACTIONS.map(String::from).to_vec()
    }

    /// Every emoji, or the ones whose English name contains `query`.
    pub fn emojis(&self, query: String) -> Vec<EmojiGroup> {
        let item = |emoji: &emojis::Emoji| EmojiItem {
            emoji: emoji.as_str().to_string(),
            name: emoji.name().to_string(),
        };
        let sections = emoji_sections(&query).into_iter();
        let groups = sections.map(|section| EmojiGroup {
            name: section.name.to_string(),
            emojis: section.emojis.into_iter().map(item).collect(),
        });
        groups.collect()
    }
}
