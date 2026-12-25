//! The people of an account: their names, and which identifiers are the same person.

use std::collections::HashMap;

#[derive(Debug, Clone, Default)]
pub struct People {
    /// Id -> best known name: the one the user gave them, or the one they gave themselves.
    pub names: HashMap<String, String>,
    /// Another identifier of a person -> the one their chat is under.
    pub aliases: HashMap<String, String>,
    /// Our own identifiers, to tell our quoted messages apart. Replies name us by the first one.
    pub me: Vec<String>,
}

impl People {
    /// The identifier the chat of this person is under, so they do not show up as two separate
    /// chats.
    pub fn canonical(&self, id: &str) -> String {
        self.aliases.get(id).map_or(id, String::as_str).to_string()
    }

    /// The other identifier of a person, when known.
    pub fn alias_of(&self, id: &str) -> Option<String> {
        self.aliases
            .iter()
            .find(|(_, canonical)| canonical.as_str() == id)
            .map(|(alias, _)| alias.clone())
    }

    /// Whether this id is one of ours, in either of its forms.
    pub fn is_me(&self, id: &str) -> bool {
        let id = self.canonical(id);
        self.me.iter().any(|mine| self.canonical(mine) == id)
    }

    /// The name of someone, under any of their identifiers.
    pub fn name(&self, id: &str) -> Option<&String> {
        self.names.get(&self.canonical(id))
    }
}

/// A placeholder for a hidden number, e.g. "+34∙∙∙∙∙∙∙70".
pub fn is_masked_number(name: &str) -> bool {
    name.contains(['∙', '•'])
}
