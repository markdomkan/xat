use super::*;

fn who(tag: &str, name: &str) -> Mention {
    Mention {
        id: format!("id-{tag}"),
        tag: tag.into(),
        name: name.into(),
    }
}

#[test]
fn numbers_are_shown_as_names() {
    let people = [who("111", "Ana"), who("1112", "Berta")];
    assert_eq!(
        decode("@111 and @1112, not @11123", &people),
        "@Ana and @Berta, not @11123"
    );
}

#[test]
fn names_are_sent_as_numbers() {
    let picked = [who("111", "Ana"), who("222", "Ana Garcia")];
    let (text, ids) = encode("@Ana Garcia, @Ana and @Anabel", &picked);
    assert_eq!(text, "@222, @111 and @Anabel");
    assert_eq!(ids, ["id-111", "id-222"]);
}

#[test]
fn someone_erased_from_the_text_is_not_mentioned() {
    let (text, ids) = encode("hello", &[who("111", "Ana")]);
    assert_eq!(text, "hello");
    assert!(ids.is_empty());
}

#[test]
fn two_people_with_one_name_keep_their_order() {
    let picked = [who("111", "Ana"), who("222", "Ana")];
    let (text, ids) = encode("@Ana @Ana @Ana", &picked);
    assert_eq!(text, "@111 @222 @222");
    assert_eq!(ids.len(), 2);
}

#[test]
fn the_name_being_typed_is_found() {
    let typed = |text: &str, cursor| typed_mention(text, cursor);
    assert_eq!(typed("@", 1), Some((0, String::new())));
    assert_eq!(typed("hi @an", 6), Some((3, "an".into())));
    assert_eq!(typed("hi @Ana Ga", 10), Some((3, "Ana Ga".into())));
    // The emoji takes two units.
    assert_eq!(typed("🙂 @a tail", 5), Some((3, "a".into())));
    assert_eq!(typed("me@example", 10), None);
    assert_eq!(typed("@ home", 6), None);
    assert_eq!(typed("@a\nb", 4), None);
    assert_eq!(typed("hello", 5), None);
}

#[test]
fn people_are_found_by_any_word_or_by_number() {
    assert!(matches("Núria Puig", "+34600000001", ""));
    assert!(matches("Núria Puig", "+34600000001", "nur"));
    assert!(matches("Núria Puig", "+34600000001", "pu"));
    assert!(matches("Núria Puig", "+34600000001", "núria p"));
    assert!(matches("Núria Puig", "+34600000001", "0001"));
    assert!(!matches("Núria Puig", "+34600000001", "uig"));
}
