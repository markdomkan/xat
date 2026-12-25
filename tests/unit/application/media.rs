use super::*;
use crate::domain::MediaKind;
use crate::testing::{ANA, FakeChannel, context, with_media};

/// A context with a photo to download, message "a" of the chat with Ana.
fn with_photo(source: &str) -> Context {
    let cx = context();
    let mut message = with_media("a", MediaKind::Image);
    message.media.as_mut().unwrap().source = source.into();
    cx.state().data.push_message(ANA, message, false);
    cx
}

fn photo(cx: &Context) -> Media {
    cx.state().data.chats[ANA].messages[0]
        .media
        .clone()
        .unwrap()
}

#[tokio::test]
async fn a_downloaded_file_is_kept() {
    let cx = with_photo("good");
    download(&cx, &FakeChannel::default(), ANA, "a").await;
    assert_eq!(photo(&cx).local.as_deref(), Some("/files/a"));
    assert!(!cx.state().transfers.is_in_progress("a"));
}

#[tokio::test]
async fn expired_media_is_uploaded_again() {
    let (cx, channel) = (with_photo("expired"), FakeChannel::default());
    download(&cx, &channel, ANA, "a").await;
    assert_eq!(
        channel.calls(),
        ["download expired", "reupload a", "download good"]
    );
    assert_eq!(photo(&cx).local.as_deref(), Some("/files/a"));
    // The new location is stored for later downloads.
    assert_eq!(photo(&cx).source, "good");
    assert!(!cx.state().transfers.is_reuploading("a"));
}

#[tokio::test]
async fn a_failed_download_is_reported_and_not_uploaded_again() {
    let (cx, channel) = (with_photo("good"), FakeChannel::offline());
    download(&cx, &channel, ANA, "a").await;
    assert_eq!(channel.calls(), ["download good"]);
    let st = cx.state();
    assert!(st.transfers.has_failed("a") && !st.transfers.is_in_progress("a"));
    assert_eq!(st.toast.as_deref(), Some("Download failed: offline"));
}

#[tokio::test]
async fn a_file_that_is_downloading_is_not_downloaded_twice() {
    let (cx, channel) = (with_photo("good"), FakeChannel::default());
    cx.state().transfers.start("a");
    download(&cx, &channel, ANA, "a").await;
    assert!(channel.calls().is_empty());
}

#[tokio::test]
async fn a_profile_picture_is_fetched_when_none_is_saved() {
    let cx = context();
    fetch_picture(&cx, &FakeChannel::default(), ANA).await;
    let found = cx.state().avatars[ANA].clone();
    assert_eq!(found, Avatar::Path(format!("/pictures/{ANA}")));
}

#[tokio::test]
async fn an_old_picture_is_shown_when_the_channel_does_not_answer() {
    let cx = context();
    fetch_picture(&cx, &FakeChannel::offline(), "old").await;
    fetch_picture(&cx, &FakeChannel::offline(), ANA).await;
    let st = cx.state();
    assert_eq!(st.avatars["old"], Avatar::Path("/pictures/old".into()));
    assert_eq!(st.avatars[ANA], Avatar::None);
}
