use super::chats::Chat;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::ops::Deref;

/// The chats by their id. It can be read like any map, but whoever changes a chat leaves it
/// written down, so only those are saved.
#[derive(Default, Deserialize)]
#[serde(from = "HashMap<String, Chat>")]
pub struct ChatMap {
    all: HashMap<String, Chat>,
    changed: HashSet<String>,
}

impl ChatMap {
    pub fn get_mut(&mut self, id: &str) -> Option<&mut Chat> {
        let chat = self.all.get_mut(id)?;
        self.changed.insert(id.to_string());
        Some(chat)
    }

    /// The chat, new if there is none.
    pub fn entry(&mut self, id: &str) -> &mut Chat {
        self.changed.insert(id.to_string());
        self.all.entry(id.to_string()).or_insert_with(|| Chat {
            jid: id.to_string(),
            ..Default::default()
        })
    }

    pub fn remove(&mut self, id: &str) -> Option<Chat> {
        self.changed.insert(id.to_string());
        self.all.remove(id)
    }

    /// The ids of what changed since the last `saved`, also of the chats that are gone.
    pub fn changed(&self) -> impl Iterator<Item = &String> {
        self.changed.iter()
    }

    pub fn saved(&mut self) {
        self.changed.clear();
    }
}

impl Deref for ChatMap {
    type Target = HashMap<String, Chat>;

    fn deref(&self) -> &Self::Target {
        &self.all
    }
}

/// None of them is saved yet.
impl From<HashMap<String, Chat>> for ChatMap {
    fn from(all: HashMap<String, Chat>) -> Self {
        let changed = all.keys().cloned().collect();
        Self { all, changed }
    }
}
