use super::*;
use crate::domain::person_color;

const ANA: &str = "34600000001@s.whatsapp.net";

#[test]
fn identifiers_say_who_they_are() {
    assert_eq!(WhatsAppIds.kind(ANA), Kind::Person);
    assert_eq!(WhatsAppIds.kind("111@lid"), Kind::Person);
    assert_eq!(WhatsAppIds.kind("123@g.us"), Kind::Group);
    assert_eq!(WhatsAppIds.kind("status@broadcast"), Kind::Hidden);
    assert_eq!(WhatsAppIds.kind("123@newsletter"), Kind::Hidden);
    assert_eq!(WhatsAppIds.label(ANA), "+34600000001");
    assert_eq!(WhatsAppIds.label("111@lid"), "111");
    assert_eq!(WhatsAppIds.number("111@lid"), None);
}

#[test]
fn the_device_is_not_part_of_the_identifier() {
    assert_eq!(strip_device("34600000001:12@s.whatsapp.net"), ANA);
    assert_eq!(strip_device(ANA), ANA);
}

#[test]
fn only_a_lid_is_another_form_of_a_number() {
    assert!(same_person(ANA, "34600000002@s.whatsapp.net").is_none());
    assert!(same_person("111@lid", "111@lid").is_none());
    let Some(Incoming::SamePerson { alias, id }) =
        same_person("111:3@lid", "34600000001:2@s.whatsapp.net")
    else {
        panic!("they are the same person");
    };
    assert_eq!((alias.as_str(), id.as_str()), ("111@lid", ANA));
}

/// Colours are worked out from the identifiers, so these must not change either.
#[test]
fn people_keep_the_colors_of_the_first_versions() {
    assert_eq!(person_color(ANA), 0x6B991A);
    assert_eq!(person_color("34600000002@s.whatsapp.net"), 0xD6333D);
}
