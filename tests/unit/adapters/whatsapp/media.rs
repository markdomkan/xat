use super::*;
use crate::domain::MediaKind;

/// After a re-upload only the location changes; the key must survive or it can't be decrypted.
#[test]
fn media_in_another_place_keeps_its_key() {
    let image = wa::message::ImageMessage {
        media_key: Some(vec![7; 32]),
        direct_path: Some("/old".into()),
        url: Some("https://mmg.whatsapp.net/old".into()),
        ..Default::default()
    };
    let message = wa::Message {
        image_message: image.into(),
        ..Default::default()
    };
    let source = Source::of(&message).moved_to("/new".into()).encode();
    let media = Media {
        source,
        ..Media::new(MediaKind::Image, "image/jpeg")
    };
    let moved = Source::read(&media).unwrap();
    assert_eq!(moved.media_key(), Some(vec![7; 32]));
    let message = moved.into_quotable(None);
    let image = message.image_message.as_option().unwrap();
    assert_eq!(
        (image.direct_path.as_deref(), image.url.as_deref()),
        (Some("/new"), None)
    );
}
