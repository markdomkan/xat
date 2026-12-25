//! Reactions that reach a message, or that wait for one that has not arrived.

use super::Chats;
use crate::domain::message::Message;
use crate::domain::people::People;
use crate::domain::reaction::Reaction;
use std::collections::VecDeque;

/// Reactions kept for messages that are not here yet.
const MAX_EARLY: usize = 1000;

/// A reaction to a message that has not arrived yet.
#[derive(Debug, Clone)]
pub struct EarlyReaction {
    pub chat: String,
    pub id: String,
    pub reaction: Reaction,
}

impl Chats {
    /// Someone reacted to a message, or removed their reaction (empty emoji). Returns whether
    /// that changed a message: a reaction to one that is not here yet waits for it.
    pub fn react(&mut self, chat: &str, id: &str, reaction: Reaction) -> bool {
        let chat = self.people.canonical(chat);
        let messages = self.chats.get_mut(&chat);
        if let Some(message) = messages.and_then(|c| c.message_mut(id)) {
            let changed = message.add_reaction(reaction, &self.people);
            self.dirty |= changed;
            return changed;
        }
        self.early_reactions.push_back(EarlyReaction {
            chat,
            id: id.to_string(),
            reaction,
        });
        if self.early_reactions.len() > MAX_EARLY {
            self.early_reactions.pop_front();
        }
        self.dirty = true;
        false
    }

    /// For reactions whose message was here under the other form of its chat.
    pub(super) fn apply_early_reactions(&mut self) {
        for early in std::mem::take(&mut self.early_reactions) {
            self.react(&early.chat, &early.id, early.reaction);
        }
    }
}

/// Give a new message the reactions that were waiting for it.
pub(super) fn take_early(
    waiting: &mut VecDeque<EarlyReaction>,
    chat: &str,
    message: &mut Message,
    people: &People,
) {
    waiting.retain(|early| {
        let for_this = early.id == message.id && people.canonical(&early.chat) == chat;
        if for_this {
            message.add_reaction(early.reaction.clone(), people);
        }
        !for_this
    });
}
