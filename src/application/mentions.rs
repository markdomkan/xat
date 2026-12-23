//! Who can be tagged with `@` while a message is written.

use super::AppState;
use crate::domain::{is_group, matches, pretty_jid, typed_mention};

/// A participant of the open group.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    /// The jid to mention, as the group knows the person.
    pub jid: String,
    /// The same person under their number when known: their picture and colour are there.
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
    if !is_group(chat) {
        return None;
    }
    let (at, query) = typed_mention(text, cursor)?;
    let mut people: Vec<Candidate> = st
        .members
        .get(chat)?
        .iter()
        .filter(|jid| !st.data.is_me(jid))
        .filter_map(|jid| {
            let person = st.data.canonical(jid);
            let name = st.data.display_name(&person);
            let number = if person.ends_with("@s.whatsapp.net") {
                pretty_jid(&person)
            } else {
                String::new()
            };
            matches(&name, &number, &query).then(|| Candidate {
                jid: jid.clone(),
                number: if number == name {
                    String::new()
                } else {
                    number
                },
                person,
                name,
            })
        })
        .collect();
    // Names before bare numbers.
    people.sort_by_cached_key(|c| (c.name.starts_with('+'), c.name.to_lowercase()));
    (!people.is_empty()).then_some((at, people))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANA: &str = "34600000001@s.whatsapp.net";
    const ME: &str = "34600000009@s.whatsapp.net";
    const GROUP: &str = "123@g.us";

    fn group() -> AppState {
        let mut st = AppState::default();
        st.data.me = vec![ME.into()];
        st.data.add_lid_mapping("111@lid", ANA);
        st.data.set_name(ANA, "Ana", true);
        let members = ["34600000002@s.whatsapp.net", "111@lid", ME].map(String::from);
        st.members.insert(GROUP.into(), members.to_vec());
        st
    }

    #[test]
    fn everyone_else_is_offered_after_an_at() {
        let (at, people) = suggestions(&group(), GROUP, "hi @", 4).unwrap();
        assert_eq!(at, 3);
        let shown: Vec<_> = people
            .iter()
            .map(|c| (c.jid.as_str(), c.name.as_str(), c.number.as_str()))
            .collect();
        assert_eq!(
            shown,
            [
                ("111@lid", "Ana", "+34600000001"),
                ("34600000002@s.whatsapp.net", "+34600000002", ""),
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
