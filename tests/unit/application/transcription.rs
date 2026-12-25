use super::*;
use crate::domain::MediaKind;
use crate::testing::{ANA, FakeChannel, context, with_media};

fn possible(cx: &Context) -> bool {
    let st = cx.state();
    let media = st.data.message(ANA, "a").unwrap().media.as_ref();
    is_possible(&st, "a", media.unwrap())
}

fn with_voice() -> Context {
    let cx = context();
    let mut st = cx.state();
    st.data
        .push_message(ANA, with_media("a", MediaKind::Voice), false);
    drop(st);
    cx
}

async fn transcribe(cx: &Context, channel: &FakeChannel) {
    assert!(request(&mut cx.state(), ANA, "a"));
    run(cx, Some(channel), ANA, "a").await;
    assert!(cx.state().transcribing.is_empty());
}

fn transcript(cx: &Context) -> Option<String> {
    let st = cx.state();
    let media = st.data.message(ANA, "a").unwrap().media.clone();
    media.unwrap().transcript
}

#[tokio::test]
async fn the_audio_is_downloaded_and_its_text_kept() {
    let cx = with_voice();
    transcribe(&cx, &FakeChannel::default()).await;
    assert_eq!(transcript(&cx).as_deref(), Some("said in /files/a"));
    assert!(cx.state().data.dirty);
    assert!(!possible(&cx));
}

#[tokio::test]
async fn it_can_be_tried_again_if_the_download_fails() {
    let cx = with_voice();
    transcribe(&cx, &FakeChannel::offline()).await;
    assert_eq!(transcript(&cx), None);
    assert!(cx.state().toast.is_some());
    assert!(possible(&cx));
}

#[test]
fn it_is_asked_for_once_and_only_for_audios() {
    let cx = with_voice();
    let mut st = cx.state();
    assert!(request(&mut st, ANA, "a"));
    assert!(!request(&mut st, ANA, "a"));
    st.transcribing.clear();
    st.transfers.start("a");
    assert!(!request(&mut st, ANA, "a"));
    st.transfers.finish("a");
    let media = &mut st.data.message_mut(ANA, "a").unwrap().media;
    media.as_mut().unwrap().kind = MediaKind::Video;
    assert!(!request(&mut st, ANA, "a"));
}

#[tokio::test]
async fn the_text_goes_away_with_a_deleted_message() {
    let cx = with_voice();
    transcribe(&cx, &FakeChannel::default()).await;
    let mut st = cx.state();
    st.data.apply_deletion(ANA, "a");
    assert!(st.data.message(ANA, "a").unwrap().media.is_none());
}
