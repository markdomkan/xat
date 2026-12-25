use super::*;
use crate::testing::{media, message, mine, with_media};

const MINUTE: Duration = Duration::from_secs(60);

#[test]
fn the_chat_list_summarises_the_last_message() {
    let text = |text: &str| Message {
        text: text.into(),
        ..message("a", 1)
    };
    assert_eq!(text("one\ntwo").summary(), "one");
    let ours = Message {
        from_me: true,
        ..text("hi")
    };
    assert_eq!(ours.summary(), "You: hi");
    let mut voice = with_media("a", MediaKind::Voice);
    voice.media.as_mut().unwrap().seconds = 65;
    assert_eq!(voice.summary(), "🎤 Voice message (1:05)");
    let deleted = Message {
        deleted: true,
        ..text("")
    };
    assert_eq!(deleted.summary(), "🚫 Message deleted");
}

#[test]
fn the_caption_of_a_photo_goes_before_its_kind() {
    let photo = Message {
        text: "one\ntwo".into(),
        from_me: true,
        ..with_media("a", MediaKind::Image)
    };
    assert_eq!(photo.summary(), "You: one");
    // The reply bar already says who wrote it.
    assert_eq!(photo.headline(), "one");
}

#[test]
fn a_sent_text_can_be_edited_for_a_while() {
    assert!(mine("a", 0).can_edit(59, MINUTE));
    assert!(!mine("a", 0).can_edit(60, MINUTE));
    assert!(!message("a", 0).can_edit(1, MINUTE));
    assert!(!mine(&Message::temporary_id(1), 0).can_edit(1, MINUTE));
    let deleted = Message {
        deleted: true,
        ..mine("a", 0)
    };
    assert!(!deleted.can_edit(1, MINUTE));
    let photo = Message {
        media: Some(media(MediaKind::Image)),
        ..mine("a", 0)
    };
    assert!(!photo.can_edit(1, MINUTE) && photo.can_delete_for_everyone(1, MINUTE));
}

#[test]
fn a_sent_message_can_be_deleted_for_everyone_for_a_while() {
    assert!(mine("a", 0).can_delete_for_everyone(59, MINUTE));
    assert!(!mine("a", 0).can_delete_for_everyone(60, MINUTE));
    assert!(!message("a", 0).can_delete_for_everyone(1, MINUTE));
}

#[test]
fn a_message_that_failed_is_not_on_its_way() {
    let mut sending = mine(&Message::temporary_id(1), 0);
    assert!(sending.is_sending());
    sending.text = crate::texts::not_sent_notice("offline");
    assert!(!sending.is_sending());
    assert!(!mine("a", 0).is_sending());
}
