use super::*;
use crate::testing::{ANA, BERTA, FakeChannel, GROUP, context};
use std::sync::atomic::Ordering;

fn set_foreground(cx: &Context, foreground: bool) {
    cx.state().set_foreground(foreground);
}

/// The library announces the user as online by itself when it connects.
fn connected() -> FakeChannel {
    let channel = FakeChannel::default();
    channel.online.store(true, Ordering::Relaxed);
    channel
}

#[tokio::test]
async fn online_only_in_front() {
    let (cx, channel) = (context(), connected());
    for foreground in [true, false, true] {
        set_foreground(&cx, foreground);
        announce(&cx, &channel).await;
        assert_eq!(channel.online.load(Ordering::Relaxed), foreground);
    }
}

#[tokio::test]
async fn offline_until_the_app_says_it_is_in_front() {
    let channel = connected();
    announce(&context(), &channel).await;
    assert!(!channel.online.load(Ordering::Relaxed));
}

#[tokio::test]
async fn leaving_without_connection_is_announced_when_it_comes_back() {
    let cx = context();
    set_foreground(&cx, true);
    set_foreground(&cx, false);
    announce(&cx, &FakeChannel::offline()).await;
    let channel = connected();
    announce(&cx, &channel).await;
    assert!(!channel.online.load(Ordering::Relaxed));
}

#[tokio::test]
async fn quick_changes_end_in_the_last_one() {
    let (cx, channel) = (context(), connected());
    set_foreground(&cx, true);
    let leave = async {
        set_foreground(&cx, false);
        announce(&cx, &channel).await;
    };
    tokio::join!(announce(&cx, &channel), leave);
    assert_eq!(channel.calls(), ["online", "offline"]);
    assert!(!channel.online.load(Ordering::Relaxed));
}

#[tokio::test]
async fn online_is_repeated_only_in_front() {
    let (cx, channel) = (context(), connected());
    keep_online(&cx, &channel).await;
    set_foreground(&cx, true);
    keep_online(&cx, &channel).await;
    keep_online(&cx, &channel).await;
    assert_eq!(channel.calls(), ["online", "online"]);
}

#[tokio::test]
async fn a_repetition_does_not_arrive_after_leaving() {
    let (cx, channel) = (context(), connected());
    set_foreground(&cx, true);
    let leave = async {
        set_foreground(&cx, false);
        announce(&cx, &channel).await;
    };
    tokio::join!(keep_online(&cx, &channel), leave);
    assert!(!channel.online.load(Ordering::Relaxed));
}

async fn open(cx: &Context, channel: &FakeChannel, id: &str) {
    assert!(cx.state().open_chat(Some(id)));
    follow_contact(cx, channel).await;
}

#[tokio::test]
async fn follows_only_the_open_contact() {
    let (cx, channel) = (context(), connected());
    set_foreground(&cx, true);
    open(&cx, &channel, ANA).await;
    open(&cx, &channel, BERTA).await;
    open(&cx, &channel, GROUP).await;
    assert_eq!(
        channel.calls(),
        [
            format!("follow {ANA}"),
            format!("unfollow {ANA}"),
            format!("follow {BERTA}"),
            format!("unfollow {BERTA}"),
        ]
    );
}

#[tokio::test]
async fn follows_again_when_xat_comes_back() {
    let (cx, channel) = (context(), connected());
    set_foreground(&cx, true);
    open(&cx, &channel, ANA).await;
    for foreground in [false, true] {
        set_foreground(&cx, foreground);
        announce(&cx, &channel).await;
    }
    // Online goes first: otherwise a channel may tell nothing.
    let (follow, unfollow) = (format!("follow {ANA}"), format!("unfollow {ANA}"));
    assert_eq!(
        channel.calls(),
        [&follow, "offline", &unfollow, "online", &follow]
    );
}

#[tokio::test]
async fn a_chat_opened_without_connection_is_followed_when_it_comes_back() {
    let (cx, before) = (context(), connected());
    set_foreground(&cx, true);
    open(&cx, &before, ANA).await;
    open(&cx, &FakeChannel::offline(), BERTA).await;
    let channel = connected();
    announce(&cx, &channel).await;
    assert_eq!(
        channel.calls(),
        [
            "online".to_string(),
            format!("unfollow {ANA}"),
            format!("follow {BERTA}"),
        ]
    );
}
