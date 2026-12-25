//! Chats saved by older versions lack what those did not store. A channel can resend a stretch of
//! the history, and the copies fill it in (see `Chats::push_message`).

use super::ports::{History, MessageRef};
use super::{AppState, Status};
use crate::domain::{Chat, Completed, Message, is_media_placeholder};

/// Messages asked for at once.
const PAGE_SIZE: usize = 50;
/// Pages asked for to restore the media of one chat.
const MAX_MEDIA_PAGES: usize = 20;

/// A stretch of the history: how many messages, and before which one.
pub struct Page {
    pub before: MessageRef,
    pub count: u32,
}

/// What to ask the channel for when this chat is opened.
pub fn to_repair(st: &mut AppState, chat: &str) -> Vec<Page> {
    let first_time = st.repaired.insert(chat.to_string());
    let group = st.data.is_group(chat);
    let connected = st.status == Status::Connected;
    let Some(chat) = st.data.chats.get_mut(chat) else {
        return Vec::new();
    };
    let mut pages = Vec::new();
    if first_time {
        pages.extend(lost_media(chat));
    }
    if connected && lacks_details(chat, group) {
        // The newest message is not resent itself. Two pages are enough.
        let sent = chat.messages.iter().rev().filter(|m| m.is_sent());
        pages.extend(
            sent.step_by(PAGE_SIZE)
                .take(2)
                .map(|m| page_before(&chat.id, m)),
        );
        st.data.dirty = true;
    }
    pages
}

fn page_before(chat: &str, m: &Message) -> Page {
    let before = MessageRef {
        chat: chat.to_string(),
        id: m.id.clone(),
        from_me: m.from_me,
        sender: None,
        ts: m.ts,
    };
    Page {
        before,
        count: PAGE_SIZE as u32,
    }
}

/// Early versions only kept a text placeholder for media. The pages go from the newest one of
/// those to the oldest.
fn lost_media(chat: &Chat) -> Vec<Page> {
    let messages = &chat.messages;
    let lost = |m: &Message| m.media.is_none() && m.is_sent() && is_media_placeholder(&m.text);
    let (Some(oldest), Some(newest)) = (
        messages.iter().position(lost),
        messages.iter().rposition(lost),
    ) else {
        return Vec::new();
    };
    let mut anchor = (newest + 1).min(messages.len() - 1);
    let mut pages = Vec::new();
    while pages.len() < MAX_MEDIA_PAGES {
        pages.push(page_before(&chat.id, &messages[anchor]));
        if anchor <= oldest || anchor < PAGE_SIZE {
            break;
        }
        anchor -= PAGE_SIZE;
    }
    log::info!("asking for {} page(s) with old media", pages.len());
    pages
}

/// Whether the chat is from before Xat stored replies, link previews, reactions, mentions or the
/// real time of our own messages. It is only asked for once.
fn lacks_details(chat: &mut Chat, group: bool) -> bool {
    let done = chat.completed;
    let recent = |lacks: fn(&Message) -> bool| chat.messages.iter().rev().take(100).any(lacks);
    let links = !done.links && recent(lacks_link);
    let mentions = !done.mentions && group && recent(lacks_mentions);
    // The newest message is not resent, so wait until it is one we received: those always have
    // the right time.
    let times = !done.times && chat.messages.last().is_some_and(|m| !m.from_me);
    chat.completed = Completed {
        quotes: true,
        links: true,
        times: done.times || times,
        reactions: true,
        mentions: true,
    };
    links || mentions || times || !done.reactions || !done.quotes
}

fn lacks_link(m: &Message) -> bool {
    m.link.is_none() && (m.text.contains("http") || m.text.contains("www."))
}

/// Only a number after an `@` can be a mention.
fn lacks_mentions(m: &Message) -> bool {
    let is_number = |after: &str| after.starts_with(|c: char| c.is_ascii_digit());
    m.mentions.is_empty() && m.text.split('@').skip(1).any(is_number)
}

/// Ask for `count` messages older than this one. They come later, like any other.
pub async fn request(history: &dyn History, before: &MessageRef, count: u32) {
    if let Err(e) = history.request_history(before, count).await {
        log::warn!("asking for older messages failed: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{ANA, message, state};

    fn with_messages(texts: &[&str]) -> AppState {
        let mut st = state();
        st.status = Status::Connected;
        for (i, text) in texts.iter().enumerate() {
            let message = Message {
                text: text.to_string(),
                ..message(&format!("m{i}"), i as i64)
            };
            st.data.push_message(ANA, message, false);
        }
        st
    }

    fn asked(st: &mut AppState) -> Vec<String> {
        let pages = to_repair(st, ANA);
        pages.into_iter().map(|page| page.before.id).collect()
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
        assert!(!st.data.chats[ANA].completed.times);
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
