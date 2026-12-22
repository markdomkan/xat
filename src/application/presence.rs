//! Whether others see the user as online: only while Xat is in front.

use super::commands::Context;
use super::ports::WhatsApp;

/// Tell WhatsApp what the state says now. If it fails there is no connection, so others don't see
/// the user online either, and connecting announces it again.
pub async fn announce(cx: &Context, whatsapp: &impl WhatsApp) {
    let _turn = cx.announcing.lock().await;
    let online = cx.state.lock().unwrap().foreground;
    if let Err(e) = whatsapp.set_online(online).await {
        log::info!("could not announce online = {online}: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{FakeWhatsApp, context};
    use super::*;
    use std::sync::atomic::Ordering;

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
}
