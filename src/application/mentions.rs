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
mod tests {
    use super::*;
    use crate::testing::{ANA, ANA_ALIAS, BERTA, GROUP, ME, state};

    fn group() -> AppState {
        let mut st = state();
        st.data.people.me = vec![ME.into()];
        st.data.add_alias(ANA_ALIAS, ANA);
        st.data.set_name(ANA, "Ana", true);
        let members = [BERTA, ANA_ALIAS, ME].map(String::from);
        st.members.insert(GROUP.into(), members.to_vec());
        st
    }

    #[test]
    fn everyone_else_is_offered_after_an_at() {
        let (at, people) = suggestions(&group(), GROUP, "hi @", 4).unwrap();
        assert_eq!(at, 3);
        let shown: Vec<_> = people
            .iter()
            .map(|c| (c.id.as_str(), c.name.as_str(), c.number.as_str()))
            .collect();
        assert_eq!(
            shown,
            [
                (ANA_ALIAS, "Ana", "+34600000001"),
                (BERTA, "+34600000002", ""),
            ]
        );
    }

    #[test]
    fn typing_narrows_the_list() {
        let st = group();
        assert_eq!(suggestions(&st, GROUP, "@an", 3).unwrap().1.len(), 1);
        assert_eq!(suggestions(&st, GROUP, "@zz", 3), None);
        assert_eq!(suggestions(&st, GROUP, "no at", 5), None);
        assert_eq!(suggestions(&st, ANA, "@", 1), None);
    }
}
