use super::*;
use crate::application::commands::Context;
use crate::application::media::download;
use crate::testing::{self, ANA, FakeChannel, FakePlayer, context_with};
use std::sync::Arc;

const PLAY: AfterDownload = AfterDownload::Play { from: 0.5 };

/// A chat with Ana whose message "a" has media of this kind.
fn with_media(kind: MediaKind) -> (Context, Arc<FakePlayer>) {
    let player = Arc::new(FakePlayer::default());
    let cx = context_with(player.clone());
    cx.state()
        .data
        .push_message(ANA, testing::with_media("a", kind), false);
    (cx, player)
}

fn ask(cx: &Context, what: AfterDownload) -> bool {
    let mut st = cx.state();
    request(&mut st, cx.tools.player.as_ref(), ANA, "a", what)
}

fn files(cx: &Context, chat: &str) -> Vec<String> {
    let files = take_files(&mut cx.state(), chat);
    files.into_iter().map(|f| f.path).collect()
}

#[tokio::test]
async fn audio_plays_when_its_download_ends() {
    let (cx, player) = with_media(MediaKind::Voice);
    assert!(ask(&cx, PLAY));
    assert!(player.orders().is_empty());
    download(&cx, &FakeChannel::default(), ANA, "a").await;
    assert_eq!(player.orders(), ["a /files/a 0.5"]);
    // It is here now, so it plays at once.
    assert!(!ask(&cx, PLAY));
    assert_eq!(player.orders().len(), 2);
}

#[tokio::test]
async fn a_document_opens_once_and_only_in_its_chat() {
    let (cx, _) = with_media(MediaKind::Document);
    assert!(ask(&cx, AfterDownload::Open));
    download(&cx, &FakeChannel::default(), ANA, "a").await;
    assert!(files(&cx, "other").is_empty());
    assert_eq!(files(&cx, ANA), ["/files/a"]);
    assert!(files(&cx, ANA).is_empty());
}

#[tokio::test]
async fn nothing_opens_after_a_failed_download() {
    let (cx, _) = with_media(MediaKind::Document);
    ask(&cx, AfterDownload::Open);
    download(&cx, &FakeChannel::offline(), ANA, "a").await;
    // Downloaded later for another reason: the old click is forgotten.
    download(&cx, &FakeChannel::default(), ANA, "a").await;
    assert!(files(&cx, ANA).is_empty());
}

#[tokio::test]
async fn only_pictures_download_when_seen_and_not_again_after_failing() {
    let seen = |cx: &Context| downloads_when_seen(&cx.state(), ANA, "a");
    assert!(!seen(&with_media(MediaKind::Video).0));
    assert!(seen(&with_media(MediaKind::Sticker).0));
    let (cx, _) = with_media(MediaKind::Image);
    assert!(seen(&cx));
    download(&cx, &FakeChannel::offline(), ANA, "a").await;
    assert!(!seen(&cx));
}

#[test]
fn stickers_do_not_open() {
    let (cx, _) = with_media(MediaKind::Sticker);
    assert!(!ask(&cx, AfterDownload::Open));
}
