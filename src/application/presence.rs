//! Who is online: others see the user only while Xat is in front, and the user sees the contact of
//! the open chat.

use super::commands::Context;
use super::ports::WhatsApp;

/// Tell WhatsApp what the state says now. If it fails there is no connection, so others don't see
/// the user online either, and connecting announces it again.
pub async fn announce(cx: &Context, whatsapp: &impl WhatsApp) {
    let mut following = cx.following.lock().await;
    let online = cx.state.lock().unwrap().foreground;
    if let Err(e) = whatsapp.set_online(online).await {
        log::info!("could not announce online = {online}: {e}");
        return;
    }
    follow(cx, whatsapp, &mut following).await;
}

/// Ask WhatsApp about the contact of the chat that is open now, and no longer about the last one.
pub async fn follow_contact(cx: &Context, whatsapp: &impl WhatsApp) {
    let mut following = cx.following.lock().await;
    follow(cx, whatsapp, &mut following).await;
}

/// If it fails there is no connection, and connecting announces, which does this again.
async fn follow(cx: &Context, whatsapp: &impl WhatsApp, following: &mut Option<String>) {
    let contact = cx.state.lock().unwrap().contact_to_follow();
    if let Some(last) = following
        .as_deref()
        .filter(|&l| contact.as_deref() != Some(l))
    {
        if let Err(e) = whatsapp.set_following(last, false).await {
            log::info!("could not stop following a contact: {e}");
            return;
        }
        *following = None;
    }
    if let Some(contact) = contact {
        match whatsapp.set_following(&contact, true).await {
            Ok(()) => *following = Some(contact),
            Err(e) => log::info!("could not follow a contact: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{FakeWhatsApp, context};
    use super::*;
    use std::sync::atomic::Ordering;

    const ANA: &str = "34600000001@s.whatsapp.net";
    const BERTA: &str = "34600000002@s.whatsapp.net";

    fn set_foreground(cx: &Context, foreground: bool) {
        cx.state.lock().unwrap().foreground = foreground;
    }

    /// The library announces the user as online by itself when it connects.
    fn connected() -> FakeWhatsApp {
        let whatsapp = FakeWhatsApp::default();
        whatsapp.online.store(true, Ordering::Relaxed);
        whatsapp
    }

    #[tokio::test]
    async fn online_only_in_front() {
        let (cx, whatsapp) = (context(), connected());
        for foreground in [true, false, true] {
            set_foreground(&cx, foreground);
            announce(&cx, &whatsapp).await;
            assert_eq!(whatsapp.online.load(Ordering::Relaxed), foreground);
        }
    }

    #[tokio::test]
    async fn offline_until_the_app_says_it_is_in_front() {
        let whatsapp = connected();
        announce(&context(), &whatsapp).await;
        assert!(!whatsapp.online.load(Ordering::Relaxed));
    }

    #[tokio::test]
    async fn leaving_without_connection_is_announced_when_it_comes_back() {
        let cx = context();
        set_foreground(&cx, true);
        set_foreground(&cx, false);
        announce(&cx, &FakeWhatsApp::offline()).await;
        let whatsapp = connected();
        announce(&cx, &whatsapp).await;
        assert!(!whatsapp.online.load(Ordering::Relaxed));
    }

    #[tokio::test]
    async fn quick_changes_end_in_the_last_one() {
        let (cx, whatsapp) = (context(), connected());
        set_foreground(&cx, true);
        let leave = async {
            set_foreground(&cx, false);
            announce(&cx, &whatsapp).await;
        };
        tokio::join!(announce(&cx, &whatsapp), leave);
        assert_eq!(whatsapp.calls(), ["online", "offline"]);
        assert!(!whatsapp.online.load(Ordering::Relaxed));
    }

    async fn open(cx: &Context, whatsapp: &FakeWhatsApp, jid: &str) {
        assert!(cx.state.lock().unwrap().open_chat(jid));
        follow_contact(cx, whatsapp).await;
    }

    #[tokio::test]
    async fn follows_only_the_open_contact() {
        let (cx, whatsapp) = (context(), connected());
        set_foreground(&cx, true);
        open(&cx, &whatsapp, ANA).await;
        open(&cx, &whatsapp, BERTA).await;
        open(&cx, &whatsapp, "123@g.us").await;
        assert_eq!(
            whatsapp.calls(),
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
        let (cx, whatsapp) = (context(), connected());
        set_foreground(&cx, true);
        open(&cx, &whatsapp, ANA).await;
        for foreground in [false, true] {
            set_foreground(&cx, foreground);
            announce(&cx, &whatsapp).await;
        }
        // Online goes first: otherwise WhatsApp tells nothing.
        let (follow, unfollow) = (format!("follow {ANA}"), format!("unfollow {ANA}"));
        assert_eq!(
            whatsapp.calls(),
            [&follow, "offline", &unfollow, "online", &follow]
        );
    }

    #[tokio::test]
    async fn a_chat_opened_without_connection_is_followed_when_it_comes_back() {
        let (cx, before) = (context(), connected());
        set_foreground(&cx, true);
        open(&cx, &before, ANA).await;
        open(&cx, &FakeWhatsApp::offline(), BERTA).await;
        let whatsapp = connected();
        announce(&cx, &whatsapp).await;
        assert_eq!(
            whatsapp.calls(),
            [
                "online".to_string(),
                format!("unfollow {ANA}"),
                format!("follow {BERTA}"),
            ]
        );
    }
}
