//! Who can be tagged with `@` while a message is written.

use super::AppState;
use crate::domain::{matches, typed_mention};

/// A participant of the open group.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    /// Who to mention, as the group knows the person.
    pub id: String,
    /// The same person under their main identifier: their picture and colour are there.
    pub person: String,
    pub name: String,
    /// Their number, when it is known and `name` is something else.
    pub number: String,
}

/// The people that fit the `@` being typed before `cursor`, and where that `@` is. `None` when
/// there is no `@` being typed in a group or nobody fits.
pub fn suggestions(
    st: &AppState,
    chat: &str,
    text: &str,
    cursor: usize,
) -> Option<(usize, Vec<Candidate>)> {
    if !st.data.is_group(chat) {
        return None;
    }
    let (at, query) = typed_mention(text, cursor)?;
    let others = st.members.get(chat)?.iter();
    let mut people: Vec<Candidate> = others
        .filter(|id| !st.data.people.is_me(id))
        .filter_map(|id| candidate(st, id, &query))
        .collect();
    // Names before bare numbers.
    people.sort_by_cached_key(|c| (c.name.starts_with('+'), c.name.to_lowercase()));
    (!people.is_empty()).then_some((at, people))
}

/// This person, if they fit what is being typed.
fn candidate(st: &AppState, id: &str, query: &str) -> Option<Candidate> {
    let person = st.data.people.canonical(id);
    let name = st.data.display_name(&person);
    let mut number = st.data.ids.number(&person).unwrap_or_default();
    if !matches(&name, &number, query) {
        return None;
    }
    if number == name {
        number.clear();
    }
    Some(Candidate {
        id: id.to_string(),
        person,
        name,
        number,
    })
}

#[cfg(test)]
#[path = "../../tests/unit/application/mentions.rs"]
mod tests;
