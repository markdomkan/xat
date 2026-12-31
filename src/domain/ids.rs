//! The identifiers of chats and people. Each channel has its own, and only the channel knows how
//! to read them: for the rest of Xat they are opaque.

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Person,
    Group,
    /// Xat does not show it, such as a channel's statuses.
    Hidden,
}

/// What the identifiers of a channel say. By default, that they are people.
pub trait Ids: Send + Sync {
    fn kind(&self, _id: &str) -> Kind {
        Kind::Person
    }

    /// The phone number of a person, if their identifier has it.
    fn number(&self, _id: &str) -> Option<String> {
        None
    }

    /// What the text of a message has after the `@` when it mentions this person.
    fn tag<'a>(&self, id: &'a str) -> &'a str {
        id
    }

    /// The person that the user writes by hand to start a chat with them, if the channel knows how to
    /// read that. They may not exist.
    fn written(&self, _text: &str) -> Option<String> {
        None
    }

    /// What to call someone whose name is unknown.
    fn label(&self, id: &str) -> String {
        self.number(id).unwrap_or_else(|| self.tag(id).to_string())
    }
}

struct Plain;

impl Ids for Plain {}

impl Default for &dyn Ids {
    fn default() -> Self {
        &Plain
    }
}
