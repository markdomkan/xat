use super::*;

#[test]
fn a_person_keeps_their_color() {
    // The colours people already had when each app worked them out by itself.
    assert_eq!(person_color(""), 0xB88705);
    assert_eq!(person_color("ana"), person_color("ana"));
    assert_ne!(person_color("ana"), person_color("berta"));
}
