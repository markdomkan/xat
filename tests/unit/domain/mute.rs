use super::*;
use crate::testing::{ANA, ANA_ALIAS};

fn mute(until: i64, changed: i64) -> Mute {
    Mute { until, changed }
}

#[test]
fn a_mute_ends_at_its_time() {
    let mut st = Chats::default();
    assert!(!st.is_muted(ANA, 10));
    st.set_mute(ANA, mute(20, 1));
    assert!(st.is_muted(ANA, 19));
    assert!(!st.is_muted(ANA, 20));
    assert!(st.chats.is_empty());
}

#[test]
fn an_old_change_does_not_undo_a_newer_one() {
    let mut st = Chats::default();
    st.set_mute(ANA, mute(Mute::OFF, 2));
    st.set_mute(ANA, mute(Mute::FOREVER, 1));
    assert!(!st.is_muted(ANA, 10));
    st.set_mute(ANA, mute(Mute::FOREVER, 3));
    assert!(st.is_muted(ANA, 10));
}

#[test]
fn a_contact_stays_muted_when_its_number_is_known() {
    let mut st = Chats::default();
    st.set_mute(ANA_ALIAS, mute(Mute::FOREVER, 1));
    st.add_alias(ANA_ALIAS, ANA);
    assert!(st.is_muted(ANA, 10));
    assert!(st.is_muted(ANA_ALIAS, 10));
}
