//! Who is online: others see the user only while Xat is in front, and the user sees the contact of
//! the open chat.

use super::commands::Context;
use super::ports::Presence;

/// Tell the channel what the state says now. If it fails there is no connection, so others don't see
/// the user online either, and connecting announces it again.
pub async fn announce(cx: &Context, presence: &dyn Presence) {
    let mut following = cx.following.lock().await;
    let online = cx.state().attention.foreground;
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
    if !cx.state().attention.foreground {
        return;
    }
    if let Err(e) = presence.set_online(true).await {
        log::debug!("could not stay online: {e}");
    }
}

/// Ask the channel about the contact of the chat that is open now, and no longer about the last one.
pub async fn follow_contact(cx: &Context, presence: &dyn Presence) {
    let mut following = cx.following.lock().await;
    follow(cx, presence, &mut following).await;
}

/// If it fails there is no connection, and connecting announces, which does this again.
async fn follow(cx: &Context, presence: &dyn Presence, following: &mut Option<String>) {
    let contact = cx.state().contact_to_follow();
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
#[path = "../../tests/unit/application/presence.rs"]
mod tests;
