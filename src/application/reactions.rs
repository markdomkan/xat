//! Our reactions to messages. Like the rest, they show at once and are undone if WhatsApp
//! refuses them.

use super::AppState;
use super::commands::Context;
use super::ports::{ReactionTarget, WhatsApp};
use crate::domain::{Reaction, is_group, same_emoji};
use crate::texts::{TextKey, localized_with};

/// React with an emoji, or remove our reaction if it is already that one. Returns whether it
/// has to be sent with `send`.
pub fn toggle(st: &mut AppState, chat: &str, id: &str, emoji: &str) -> bool {
    let now = st.now() * 1000;
    let Some(m) = st.data.find_msg_mut(chat, id).filter(|m| m.can_react()) else {
        return false;
    };
    let old = m.my_reaction().cloned();
    let current = old.as_ref().map_or("", |r| r.emoji.as_str());
    let emoji = if same_emoji(current, emoji) {
        ""
    } else {
        emoji
    };
    m.set_my_reaction(Some(Reaction {
        sender_jid: None,
        emoji: emoji.to_string(),
        // Always newer than the previous one, whatever the clock says.
        ts: old.as_ref().map_or(now, |r| now.max(r.ts + 1)),
    }));
    st.data.dirty = true;
    st.changing_reactions.entry(id.to_string()).or_insert(old);
    true
}

/// Send our reaction as it is now. After several quick changes only the last one goes out.
pub async fn send(cx: &Context, whatsapp: &impl WhatsApp, chat: &str, id: &str) {
    let _turn = cx.reactions.acquire().await;
    let (target, sent) = {
        let mut st = cx.state.lock().unwrap();
        if !st.changing_reactions.contains_key(id) {
            return; // An earlier turn already sent it.
        }
        let Some(m) = st.data.find_msg_mut(chat, id) else {
            return;
        };
        let Some(mine) = m.my_reaction().cloned() else {
            return;
        };
        let target = ReactionTarget {
            chat: chat.to_string(),
            id: id.to_string(),
            from_me: m.from_me,
            participant: m
                .sender_jid
                .clone()
                .filter(|_| is_group(chat) && !m.from_me),
        };
        (target, mine)
    };
    let result = whatsapp.react(&target, &sent.emoji).await;

    let mut st = cx.state.lock().unwrap();
    let mine = st.data.find_msg_mut(chat, id).and_then(|m| m.my_reaction());
    // If it changed in the meantime, the next turn sends the new one.
    let settled = mine == Some(&sent);
    match result {
        Ok(()) if settled => {
            st.changing_reactions.remove(id);
        }
        Ok(()) => {
            if let Some(confirmed) = st.changing_reactions.get_mut(id) {
                *confirmed = Some(sent);
            }
        }
        Err(e) if settled => {
            if let Some(confirmed) = st.changing_reactions.remove(id)
                && let Some(m) = st.data.find_msg_mut(chat, id)
            {
                m.set_my_reaction(confirmed);
                st.data.dirty = true;
            }
            st.toast = Some(localized_with(TextKey::CouldNotReact, e.to_string()));
        }
        Err(e) => log::warn!("a reaction that changed later could not be sent: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{FakeWhatsApp, context};
    use super::*;

    const ANA: &str = "34600000001@s.whatsapp.net";
    const GROUP: &str = "123@g.us";

    fn with_message(chat: &str, id: &str, from_me: bool) -> Context {
        let cx = context();
        let message = serde_json::json!({
            "id": id, "from_me": from_me, "sender": null, "sender_jid": ANA, "text": "hi", "ts": 1
        });
        let message = serde_json::from_value(message).unwrap();
        let mut st = cx.state.lock().unwrap();
        st.data.push_message(chat, message, false);
        drop(st);
        cx
    }

    fn choose(cx: &Context, chat: &str, emoji: &str) -> bool {
        toggle(&mut cx.state.lock().unwrap(), chat, "a", emoji)
    }

    /// Our reaction on screen.
    fn mine(cx: &Context, chat: &str) -> String {
        let mut st = cx.state.lock().unwrap();
        let m = st.data.find_msg_mut(chat, "a").unwrap();
        m.my_reaction().map_or(String::new(), |r| r.emoji.clone())
    }

    #[tokio::test]
    async fn a_reaction_can_be_changed_and_removed() {
        let (cx, whatsapp) = (with_message(GROUP, "a", false), FakeWhatsApp::default());
        for (choice, shown) in [("👍", "👍"), ("❤️", "❤️"), ("❤", "")] {
            assert!(choose(&cx, GROUP, choice));
            assert_eq!(mine(&cx, GROUP), shown);
            send(&cx, &whatsapp, GROUP, "a").await;
        }
        let sent = ["👍", "❤️", ""].map(|e| format!("react a of {ANA} {e:?}"));
        assert_eq!(whatsapp.calls(), sent);
        assert!(cx.state.lock().unwrap().changing_reactions.is_empty());
    }

    #[tokio::test]
    async fn our_own_messages_need_no_author() {
        let (cx, whatsapp) = (with_message(GROUP, "a", true), FakeWhatsApp::default());
        choose(&cx, GROUP, "👍");
        send(&cx, &whatsapp, GROUP, "a").await;
        assert_eq!(whatsapp.calls(), ["react a of - \"👍\""]);
    }

    #[tokio::test]
    async fn after_quick_changes_only_the_last_one_is_sent() {
        let (cx, whatsapp) = (with_message(ANA, "a", false), FakeWhatsApp::default());
        choose(&cx, ANA, "👍");
        choose(&cx, ANA, "😂");
        send(&cx, &whatsapp, ANA, "a").await;
        send(&cx, &whatsapp, ANA, "a").await;
        assert_eq!(whatsapp.calls().len(), 1);
        assert!(whatsapp.calls()[0].contains("😂"));
    }

    #[tokio::test]
    async fn a_reaction_that_fails_goes_back_to_the_one_whatsapp_has() {
        let cx = with_message(ANA, "a", false);
        choose(&cx, ANA, "👍");
        send(&cx, &FakeWhatsApp::default(), ANA, "a").await;
        choose(&cx, ANA, "😂");
        choose(&cx, ANA, "🙏");
        send(&cx, &FakeWhatsApp::offline(), ANA, "a").await;
        assert_eq!(mine(&cx, ANA), "👍");
        assert!(cx.state.lock().unwrap().toast.is_some());
    }

    #[test]
    fn messages_not_sent_yet_or_deleted_get_no_reaction() {
        let cx = with_message(ANA, "local-1", true);
        assert!(!toggle(&mut cx.state.lock().unwrap(), ANA, "local-1", "👍"));
        let cx = with_message(ANA, "a", false);
        cx.state.lock().unwrap().data.apply_revoke(ANA, "a");
        assert!(!choose(&cx, ANA, "👍"));
    }
}
