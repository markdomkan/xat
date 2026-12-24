//! Who is online: others see the user only while Xat is in front, and the user sees the contact of
//! the open chat.

use super::commands::Context;
use super::ports::Presence;

/// Tell WhatsApp what the state says now. If it fails there is no connection, so others don't see
/// the user online either, and connecting announces it again.
pub async fn announce(cx: &Context, presence: &dyn Presence) {
    let mut following = cx.following.lock().await;
    let online = cx.state.lock().unwrap().foreground;
    if let Err(e) = presence.set_online(online).await {
        log::info!("could not announce online = {online}: {e}");
        return;
    }
    follow(cx, presence, &mut following).await;
}

/// Say again that the user is here: a service may stop showing someone online who says it only
/// once. Out of front there is nothing to repeat.
pub async fn keep_online(cx: &Context, presence: &dyn Presence) {
    let _turn = cx.following.lock().await;
    if !cx.state.lock().unwrap().foreground {
        return;
    }
    if let Err(e) = presence.set_online(true).await {
        log::debug!("could not stay online: {e}");
    }
}

/// Ask WhatsApp about the contact of the chat that is open now, and no longer about the last one.
pub async fn follow_contact(cx: &Context, presence: &dyn Presence) {
    let mut following = cx.following.lock().await;
    follow(cx, presence, &mut following).await;
}

/// If it fails there is no connection, and connecting announces, which does this again.
async fn follow(cx: &Context, presence: &dyn Presence, following: &mut Option<String>) {
    let contact = cx.state.lock().unwrap().contact_to_follow();
    if let Some(last) = following
        .as_deref()
        .filter(|&l| contact.as_deref() != Some(l))
    {
        if let Err(e) = presence.set_following(last, false).await {
            log::info!("could not stop following a contact: {e}");
            return;
        }
        *following = None;
    }
    if let Some(contact) = contact {
        match presence.set_following(&contact, true).await {
            Ok(()) => *following = Some(contact),
            Err(e) => log::info!("could not follow a contact: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{FakeChannel, context};
    use super::*;
    use std::sync::atomic::Ordering;

    const ANA: &str = "34600000001@s.whatsapp.net";
    const BERTA: &str = "34600000002@s.whatsapp.net";

    fn set_foreground(cx: &Context, foreground: bool) {
        cx.state.lock().unwrap().foreground = foreground;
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

    async fn open(cx: &Context, channel: &FakeChannel, jid: &str) {
        assert!(cx.state.lock().unwrap().open_chat(Some(jid)));
        follow_contact(cx, channel).await;
    }

    #[tokio::test]
    async fn follows_only_the_open_contact() {
        let (cx, channel) = (context(), connected());
        set_foreground(&cx, true);
        open(&cx, &channel, ANA).await;
        open(&cx, &channel, BERTA).await;
        open(&cx, &channel, "123@g.us").await;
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
        // Online goes first: otherwise WhatsApp tells nothing.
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
}
