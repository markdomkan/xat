//! The messages from before this computer was linked, which arrive all together.

use super::body::{content, link_of, mentions_of, quote_of};
use super::change_of;
use crate::adapters::whatsapp::ids::{WhatsAppIds, same_person, strip_device};
use crate::adapters::whatsapp::media::Thumbnails;
use crate::application::incoming::{ChatSummary, Incoming};
use crate::domain::{Ids, Kind, Message, Reaction, is_masked_number};
use whatsapp_rust::prelude::*;

/// The reactions that come inside a message of the history. Their key is the one of the
/// reaction, so it says who reacted.
pub(super) fn reactions(message: &wa::WebMessageInfo, chat: &str, group: bool) -> Vec<Reaction> {
    let read = |r: &wa::Reaction| {
        let key = r.key.as_option()?;
        let sender = match key.from_me {
            Some(true) => None,
            _ if group => Some(key.participant.clone()?),
            _ => Some(chat.to_string()),
        };
        Some(Reaction {
            sender_id: sender.map(|s| strip_device(&s)),
            emoji: r.text.clone().unwrap_or_default(),
            ts: r.sender_timestamp_ms.unwrap_or(0),
        })
    };
    message.reactions.iter().filter_map(read).collect()
}

/// What a piece of the history says.
pub fn history(sync: &wa::HistorySync, thumbnails: &Thumbnails) -> Vec<Incoming> {
    let forms = sync.phone_number_to_lid_mappings.iter();
    let forms = forms.filter_map(|m| same_person(m.lid_jid.as_ref()?, m.pn_jid.as_ref()?));
    let names = sync.pushnames.iter().filter_map(|p| {
        Some(Incoming::OwnName {
            id: strip_device(p.id.as_ref()?),
            name: p.pushname.clone()?,
        })
    });
    let chats = sync.conversations.iter();
    let chats = chats.flat_map(|c| conversation(c, thumbnails));
    forms.chain(names).chain(chats).collect()
}

fn conversation(conversation: &wa::Conversation, thumbnails: &Thumbnails) -> Vec<Incoming> {
    let mut events = Vec::new();
    if let (Some(lid), Some(pn)) = (&conversation.lid_jid, &conversation.pn_jid) {
        events.extend(same_person(lid, pn));
    }
    let chat = strip_device(&conversation.id);
    if WhatsAppIds.kind(&chat) == Kind::Hidden {
        return events;
    }
    let messages = conversation.messages.iter();
    for message in messages.filter_map(|m| m.message.as_option()) {
        events.extend(old_message(message, &chat, thumbnails));
    }
    events.push(Incoming::ChatSummary(summary(conversation, chat)));
    events
}

fn summary(conversation: &wa::Conversation, chat: String) -> ChatSummary {
    let name = conversation.name.as_ref();
    let name = name.or(conversation.display_name.as_ref());
    let last = conversation.conversation_timestamp;
    let last = last.or(conversation.last_msg_timestamp);
    ChatSummary {
        chat,
        name: name
            .filter(|n| !n.is_empty() && !is_masked_number(n))
            .cloned(),
        unread: conversation.unread_count,
        last_ts: last.unwrap_or(0) as i64,
    }
}

fn old_message(message: &wa::WebMessageInfo, chat: &str, thumbnails: &Thumbnails) -> Vec<Incoming> {
    let (Some(key), Some(body)) = (message.key.as_option(), message.message.as_option()) else {
        return Vec::new();
    };
    if let Some(change) = change_of(body, chat, thumbnails) {
        return change.into_iter().collect();
    }
    let id = key.id.clone().unwrap_or_default();
    let Some((text, media)) = content(body, &id, thumbnails) else {
        return Vec::new();
    };
    let group = WhatsAppIds.kind(chat) == Kind::Group;
    let from_me = key.from_me.unwrap_or(false);
    let sender = key.participant.as_ref().or(message.participant.as_ref());
    let sender_id = sender.filter(|_| group).map(|s| strip_device(s));
    let read = Message {
        from_me,
        sender_name: message.push_name.clone().filter(|_| group),
        text,
        mentions: mentions_of(body),
        ts: message.message_timestamp.unwrap_or(0) as i64,
        media,
        quote: quote_of(body, &id, thumbnails),
        link: link_of(body, &id, thumbnails),
        reactions: reactions(message, chat, group),
        sender_id: sender_id.clone(),
        id,
        ..Default::default()
    };
    // In chats with one person the sender is the chat itself.
    let author = sender_id.or_else(|| (!group && !from_me).then(|| chat.to_string()));
    let name = author.zip(message.push_name.clone());
    let name = name.map(|(id, name)| Incoming::OwnName { id, name });
    let message = Incoming::OldMessage {
        chat: chat.to_string(),
        message: read,
    };
    name.into_iter().chain([message]).collect()
}
