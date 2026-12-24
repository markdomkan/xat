//! Chats saved by older versions lack what those did not store. The phone can resend a stretch of
//! the history, and the copies fill it in (see `Chats::push_message`).

use super::ports::HistoryAnchor;
use super::{AppState, Status};
use crate::domain::{Chat, Msg, is_media_placeholder};

/// Messages asked for at once.
const PAGE: usize = 50;
/// Pages asked for to restore the media of one chat.
const MAX_MEDIA_PAGES: usize = 20;

/// What to ask the phone for when this chat is opened: how many messages, and before which one.
pub fn to_repair(st: &mut AppState, chat: &str) -> Vec<(HistoryAnchor, i32)> {
    let first_time = st.repaired.insert(chat.to_string());
    let group = st.data.is_group(chat);
    let connected = st.status == Status::Connected;
    let Some(chat) = st.data.chats.get_mut(chat) else {
        return Vec::new();
    };
    let mut pages = Vec::new();
    if first_time {
        pages.extend(lost_media(&chat.messages));
    }
    if connected && lacks_details(chat, group) {
        // The newest message is not resent itself. Two pages are enough.
        let sent = chat.messages.iter().rev().filter(|m| m.has_server_id());
        pages.extend(sent.step_by(PAGE).take(2).map(before));
        st.data.dirty = true;
    }
    pages
}

fn before(m: &Msg) -> (HistoryAnchor, i32) {
    let anchor = HistoryAnchor {
        id: m.id.clone(),
        from_me: m.from_me,
        ts: m.ts,
    };
    (anchor, PAGE as i32)
}

/// Early versions only kept a text placeholder for media. The pages go from the newest one of
/// those to the oldest.
fn lost_media(messages: &[Msg]) -> Vec<(HistoryAnchor, i32)> {
    let lost = |m: &Msg| m.media.is_none() && m.has_server_id() && is_media_placeholder(&m.text);
    let (Some(oldest), Some(newest)) = (
        messages.iter().position(lost),
        messages.iter().rposition(lost),
    ) else {
        return Vec::new();
    };
    let mut anchor = (newest + 1).min(messages.len() - 1);
    let mut pages = Vec::new();
    while pages.len() < MAX_MEDIA_PAGES {
        pages.push(before(&messages[anchor]));
        if anchor <= oldest || anchor < PAGE {
            break;
        }
        anchor -= PAGE;
    }
    log::info!("asking for {} page(s) with old media", pages.len());
    pages
}

/// Whether the chat is from before Xat stored replies, link previews, reactions, mentions or the
/// real time of our own messages. It is only asked for once.
fn lacks_details(chat: &mut Chat, group: bool) -> bool {
    let recent = |lacks: fn(&Msg) -> bool| chat.messages.iter().rev().take(100).any(lacks);
    let links = !chat.links_synced
        && recent(|m| m.link.is_none() && (m.text.contains("http") || m.text.contains("www.")));
    // Only a number after an `@` can be a mention.
    let mentions = !chat.mentions_synced
        && group
        && recent(|m| {
            let mut after_at = m.text.split('@').skip(1);
            m.mentions.is_empty()
                && after_at.any(|after| after.starts_with(|c: char| c.is_ascii_digit()))
        });
    // The newest message is not resent, so wait until it is one we received: those always have
    // the right time.
    let times = !chat.times_synced && chat.messages.last().is_some_and(|m| !m.from_me);
    let lacks = links || mentions || times || !chat.reactions_synced || !chat.quotes_synced;
    chat.links_synced = true;
    chat.mentions_synced = true;
    chat.times_synced |= times;
    chat.reactions_synced = true;
    chat.quotes_synced = true;
    lacks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::fakes::state;

    const ANA: &str = "34600000001@s.whatsapp.net";

    fn with_messages(texts: &[&str]) -> AppState {
        let mut st = state();
        st.status = Status::Connected;
        for (i, text) in texts.iter().enumerate() {
            let msg = serde_json::json!({
                "id": format!("m{i}"), "from_me": false, "sender": null, "text": text, "ts": i
            });
            let msg = serde_json::from_value(msg).unwrap();
            st.data.push_message(ANA, msg, false);
        }
        st
    }

    fn asked(st: &mut AppState) -> Vec<String> {
        let pages = to_repair(st, ANA);
        pages.into_iter().map(|(anchor, _)| anchor.id).collect()
    }

    #[test]
    fn a_chat_is_completed_once_and_only_when_connected() {
        let mut st = with_messages(&["hello"; 120]);
        st.status = Status::Starting;
        assert!(asked(&mut st).is_empty());
        st.status = Status::Connected;
        assert_eq!(asked(&mut st), ["m119", "m69"]);
        assert!(asked(&mut st).is_empty());
    }

    #[test]
    fn our_own_times_wait_for_a_received_message() {
        let mut st = with_messages(&["hello"]);
        let chat = st.data.chat_mut(ANA);
        chat.messages[0].from_me = true;
        asked(&mut st);
        assert!(!st.data.chats[ANA].times_synced);
        st.data.chat_mut(ANA).messages[0].from_me = false;
        assert_eq!(asked(&mut st), ["m0"]);
        assert!(asked(&mut st).is_empty());
    }

    #[test]
    fn lost_media_is_asked_from_the_newest_to_the_oldest() {
        let mut texts = vec!["hello"; 200];
        texts[10] = "📷 Photo";
        texts[130] = "📷 Photo";
        let mut st = with_messages(&texts);
        st.status = Status::Starting;
        assert_eq!(asked(&mut st), ["m131", "m81", "m31"]);
        assert!(asked(&mut st).is_empty());
    }
}
