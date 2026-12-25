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
