//! Our reactions to messages. Like the rest, they show at once and are undone if the
//! channel refuses them.

use super::commands::Context;
use super::ports::{MessageRef, Reactions};
use super::{AppState, messages};
use crate::domain::{Message, Reaction, same_emoji};
use crate::texts::{TextKey, localized_with};

/// React with an emoji, or remove our reaction if it is already that one. Returns whether it
/// has to be sent with `send`.
pub fn toggle(st: &mut AppState, chat: &str, id: &str, emoji: &str) -> bool {
    let now = st.now() * 1000;
    let Some(m) = st.data.message_mut(chat, id).filter(|m| m.can_react()) else {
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
        sender_id: None,
        emoji: emoji.to_string(),
        // Always newer than the previous one, whatever the clock says.
        ts: old.as_ref().map_or(now, |r| now.max(r.ts + 1)),
    }));
    st.data.dirty = true;
    st.changing_reactions.entry(id.to_string()).or_insert(old);
    true
}

/// Send our reaction as it is now. After several quick changes only the last one goes out.
pub async fn send(cx: &Context, reactions: &dyn Reactions, chat: &str, id: &str) {
    let _turn = cx.reactions.acquire().await;
    let Some((message, mine)) = unsent(&cx.state(), chat, id) else {
        return;
    };
    let sent = reactions.react(&message, &mine.emoji).await;
    let mut st = cx.state();
    // If it changed in the meantime, the next turn sends the new one.
    let settled = st.data.message(chat, id).and_then(Message::my_reaction) == Some(&mine);
    match sent {
        Ok(()) if settled => {
            st.changing_reactions.remove(id);
        }
        Ok(()) => {
            if let Some(confirmed) = st.changing_reactions.get_mut(id) {
                *confirmed = Some(mine);
            }
        }
        Err(e) if settled => {
            undo(&mut st, chat, id);
            st.toast = Some(localized_with(TextKey::CouldNotReact, e.to_string()));
        }
        Err(e) => log::warn!("a reaction that changed later could not be sent: {e}"),
    }
}

/// Our reaction to a message, unless an earlier turn already sent it.
fn unsent(st: &AppState, chat: &str, id: &str) -> Option<(MessageRef, Reaction)> {
    if !st.changing_reactions.contains_key(id) {
        return None;
    }
    let message = st.data.message(chat, id)?;
    let mine = message.my_reaction()?.clone();
    Some((messages::reference(st, chat, message), mine))
}

/// Go back to the reaction that the channel has.
fn undo(st: &mut AppState, chat: &str, id: &str) {
    let Some(confirmed) = st.changing_reactions.remove(id) else {
        return;
    };
    if let Some(m) = st.data.message_mut(chat, id) {
        m.set_my_reaction(confirmed);
        st.data.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{ANA, FakeChannel, GROUP, context, message};

    fn with_message(chat: &str, id: &str, from_me: bool) -> Context {
        let cx = context();
        let message = Message {
            from_me,
            sender_id: Some(ANA.into()),
            ..message(id, 1)
        };
        let mut st = cx.state();
        st.data.push_message(chat, message, false);
        drop(st);
        cx
    }

    fn choose(cx: &Context, chat: &str, emoji: &str) -> bool {
        toggle(&mut cx.state(), chat, "a", emoji)
    }

    /// Our reaction on screen.
    fn mine(cx: &Context, chat: &str) -> String {
        let mut st = cx.state();
        let m = st.data.message_mut(chat, "a").unwrap();
        m.my_reaction().map_or(String::new(), |r| r.emoji.clone())
    }

    #[tokio::test]
    async fn a_reaction_can_be_changed_and_removed() {
        let (cx, channel) = (with_message(GROUP, "a", false), FakeChannel::default());
        for (choice, shown) in [("👍", "👍"), ("❤️", "❤️"), ("❤", "")] {
            assert!(choose(&cx, GROUP, choice));
            assert_eq!(mine(&cx, GROUP), shown);
            send(&cx, &channel, GROUP, "a").await;
        }
        let sent = ["👍", "❤️", ""].map(|e| format!("react a of {ANA} {e:?}"));
        assert_eq!(channel.calls(), sent);
        assert!(cx.state().changing_reactions.is_empty());
    }

    #[tokio::test]
    async fn our_own_messages_need_no_author() {
        let (cx, channel) = (with_message(GROUP, "a", true), FakeChannel::default());
        choose(&cx, GROUP, "👍");
        send(&cx, &channel, GROUP, "a").await;
        assert_eq!(channel.calls(), ["react a of - \"👍\""]);
    }

    #[tokio::test]
    async fn after_quick_changes_only_the_last_one_is_sent() {
        let (cx, channel) = (with_message(ANA, "a", false), FakeChannel::default());
        choose(&cx, ANA, "👍");
        choose(&cx, ANA, "😂");
        send(&cx, &channel, ANA, "a").await;
        send(&cx, &channel, ANA, "a").await;
        assert_eq!(channel.calls().len(), 1);
        assert!(channel.calls()[0].contains("😂"));
    }

    #[tokio::test]
    async fn a_reaction_that_fails_goes_back_to_the_one_the_channel_has() {
        let cx = with_message(ANA, "a", false);
        choose(&cx, ANA, "👍");
        send(&cx, &FakeChannel::default(), ANA, "a").await;
        choose(&cx, ANA, "😂");
        choose(&cx, ANA, "🙏");
        send(&cx, &FakeChannel::offline(), ANA, "a").await;
        assert_eq!(mine(&cx, ANA), "👍");
        assert!(cx.state().toast.is_some());
    }

    #[test]
    fn messages_not_sent_yet_or_deleted_get_no_reaction() {
        let cx = with_message(ANA, "local-1", true);
        assert!(!toggle(&mut cx.state(), ANA, "local-1", "👍"));
        let cx = with_message(ANA, "a", false);
        cx.state().data.apply_deletion(ANA, "a");
        assert!(!choose(&cx, ANA, "👍"));
    }
}
