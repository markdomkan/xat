//! What chats and people are called on screen.

use super::Chats;
use crate::domain::mention::{Mention, decode};
use crate::domain::message::{Message, Quote};
use crate::domain::people::is_masked_number;
use crate::texts::{TextKey, localized};
use std::borrow::Cow;

/// Who wrote something, as it is shown.
#[derive(Debug, PartialEq)]
pub enum Author {
    Me,
    Other { id: Option<String>, name: String },
}

impl Chats {
    pub fn set_name(&mut self, id: &str, name: &str, overwrite: bool) {
        if name.trim().is_empty() {
            return;
        }
        let id = self.people.canonical(id);
        if overwrite || !self.people.names.contains_key(&id) {
            self.people.names.insert(id, name.to_string());
            self.dirty = true;
        }
    }

    /// Groups: the name of the group. Chats with one person: the contact name first, because the
    /// one that comes with the chat can be a masked number.
    pub fn display_name(&self, id: &str) -> String {
        let chat_name = self
            .chats
            .get(id)
            .and_then(|c| c.name.as_ref())
            .filter(|n| !n.is_empty() && !is_masked_number(n));
        let contact_name = self.people.names.get(id).filter(|n| !is_masked_number(n));
        let best = if self.is_group(id) {
            chat_name.or(contact_name)
        } else {
            contact_name.or(chat_name)
        };
        best.cloned().unwrap_or_else(|| self.ids.label(id))
    }

    /// Who the user writes by hand, if there is no chat with them yet.
    pub fn someone_new(&self, text: &str) -> Option<String> {
        let id = self.ids.written(text)?;
        let is_known = self.people.me.contains(&id) || self.chats.get(&id).is_some();
        (!is_known).then_some(id)
    }

    /// Who wrote a message of a group.
    pub fn sender_name(&self, message: &Message) -> String {
        self.known_name(message.sender_id.as_deref(), message.sender_name.as_ref())
    }

    fn known_name(&self, id: Option<&str>, own_name: Option<&String>) -> String {
        id.and_then(|id| self.people.name(id))
            .or(own_name)
            .cloned()
            .or_else(|| id.map(|id| self.ids.label(id)))
            .unwrap_or_default()
    }

    /// Who wrote the message that a reply of this chat quotes. The original may be gone.
    pub fn quoted_author(&self, chat: &str, quote: &Quote) -> Author {
        let original = self.message(chat, &quote.id);
        let from_me = match (original, &quote.sender_id) {
            (Some(original), _) => original.from_me,
            (None, Some(sender)) => self.people.is_me(sender),
            (None, None) => false,
        };
        if from_me {
            return Author::Me;
        }
        if !self.is_group(chat) {
            return Author::Other {
                id: Some(chat.to_string()),
                name: self.display_name(chat),
            };
        }
        let sender = quote.sender_id.as_deref();
        let sender = sender.or_else(|| original?.sender_id.as_deref());
        let id = sender.map(|id| self.people.canonical(id));
        let own_name = original.and_then(|m| m.sender_name.as_ref());
        Author::Other {
            name: self.known_name(id.as_deref(), own_name),
            id,
        }
    }

    /// The people tagged in a text, with the name to show for each.
    pub fn mentioned(&self, ids: &[String]) -> Vec<Mention> {
        let mention = |id: &String| {
            let person = self.people.canonical(id);
            let name = match self.people.names.get(&person) {
                None if self.people.is_me(&person) => localized(TextKey::You),
                _ => self.display_name(&person),
            };
            Mention {
                id: id.clone(),
                tag: self.ids.tag(id).to_string(),
                name,
            }
        };
        ids.iter().map(mention).collect()
    }

    /// A text with the names of the people it mentions.
    pub fn readable(&self, text: &str, mentions: &[String]) -> String {
        decode(text, &self.mentioned(mentions))
    }

    /// The message as it is shown: with names in place of the tags of the mentions.
    pub fn named<'a>(&self, message: &'a Message) -> Cow<'a, Message> {
        if message.mentions.is_empty() {
            return Cow::Borrowed(message);
        }
        Cow::Owned(Message {
            text: self.readable(&message.text, &message.mentions),
            ..message.clone()
        })
    }
}
