//! WhatsApp's messages turned into ours.

mod body;
mod history;

use self::body::{content, link_of, mentions_of, quote_of};
use super::ids::{WhatsAppIds, id as id_of, same_person};
use super::media::Thumbnails;
use crate::application::incoming::{Arrival, Edit, Incoming};
use crate::domain::{Ids, Kind, Message, Reaction};
use whatsapp_rust::prelude::*;
use whatsapp_rust::types::events::{DecryptFailMode, UndecryptableMessage};
use whatsapp_rust::types::message::MessageSource;

pub use self::history::history;

/// Shown while another copy of a message that could not be decrypted arrives.
// Saved as they are, in English: `texts::shown` translates them.
const WAITING: &str = "⏳ Waiting for this message. This may take a while.";
/// Shown for messages that WhatsApp only sends to the phone, such as "view once".
const OPEN_ON_PHONE: &str = "📱 Open WhatsApp on your phone to see this message.";

/// An edit or a "deleted for everyone". `None` if the message is something else; nothing inside if
/// it only matters to the protocol.
fn change_of(message: &wa::Message, chat: &str, thumbnails: &Thumbnails) -> Option<Vec<Incoming>> {
    use wa::message::protocol_message::Type;
    let p = message.get_base_message().protocol_message.as_option()?;
    let Some(id) = p.key.as_option().and_then(|k| k.id.clone()) else {
        return Some(Vec::new());
    };
    let chat = chat.to_string();
    let change = match p.r#type {
        Some(Type::REVOKE) => Some(Incoming::Deleted { chat, id }),
        Some(Type::MESSAGE_EDIT) => p.edited_message.as_option().map(|new| {
            Incoming::Edited(Edit {
                text: new
                    .text_content()
                    .or_else(|| new.get_caption())
                    .unwrap_or_default()
                    .to_string(),
                mentions: mentions_of(new),
                // The edited text carries its own preview (or none if the link was removed).
                link: link_of(new, &format!("{id}.edit"), thumbnails),
                chat,
                id,
            })
        }),
        _ => None,
    };
    Some(change.into_iter().collect())
}

/// A reaction. `None` if the message is something else; nothing inside if it is for no message.
fn reaction_of(message: &wa::Message, info: &MessageInfo) -> Option<Vec<Incoming>> {
    let r = message.get_base_message().reaction_message.as_option()?;
    let src = &info.source;
    let id = r.key.as_option().and_then(|k| k.id.clone());
    let reacted = id.map(|id| Incoming::Reacted {
        chat: id_of(&src.chat),
        id,
        reaction: Reaction {
            sender_id: (!src.is_from_me).then(|| id_of(&src.sender)),
            emoji: r.text.clone().unwrap_or_default(),
            ts: r
                .sender_timestamp_ms
                .unwrap_or_else(|| info.timestamp.timestamp_millis()),
        },
    });
    Some(reacted.into_iter().collect())
}

/// What a message that has just arrived says.
pub fn live(message: &wa::Message, info: &MessageInfo, thumbnails: &Thumbnails) -> Vec<Incoming> {
    let chat = id_of(&info.source.chat);
    let id = info.id.clone();
    let not_shown = Incoming::NotShown {
        chat: chat.clone(),
        id: id.clone(),
    };
    if let Some(change) = change_of(message, &chat, thumbnails) {
        return change.into_iter().chain([not_shown]).collect();
    }
    if let Some(reaction) = reaction_of(message, info) {
        let mut events = contact_of(info);
        events.extend(reaction);
        events.push(not_shown);
        return events;
    }
    let Some((text, media)) = content(message, &id, thumbnails) else {
        return vec![not_shown];
    };
    let mut events = contact_of(info);
    events.push(Incoming::Message(Arrival {
        message: Message {
            media,
            mentions: mentions_of(message),
            quote: quote_of(message, &id, thumbnails),
            link: link_of(message, &id, thumbnails),
            ..message_of(info, text)
        },
        chat,
        late: info.is_offline,
    }));
    events
}

/// A message that could not be decrypted: say so in the chat instead of losing it silently.
/// The library asks for another copy, which replaces the notice.
pub fn undecryptable(event: &UndecryptableMessage) -> Vec<Incoming> {
    let info = &event.info;
    let chat = id_of(&info.source.chat);
    log::warn!("could not decrypt message {}", info.id);
    // The sender marks as hidden what is not a bubble, such as reactions.
    if event.decrypt_fail_mode == DecryptFailMode::Hide || WhatsAppIds.kind(&chat) == Kind::Hidden {
        return Vec::new();
    }
    let copy_expected = !event.unavailable_type.is_unrecoverable_fanout();
    let text = if copy_expected {
        WAITING
    } else {
        OPEN_ON_PHONE
    };
    let mut events = contact_of(info);
    events.push(Incoming::Unreadable {
        arrival: Arrival {
            chat,
            message: message_of(info, text.into()),
            late: info.is_offline,
        },
        copy_expected,
    });
    events
}

/// The name of the sender and the two forms of their jid.
fn contact_of(info: &MessageInfo) -> Vec<Incoming> {
    let src = &info.source;
    let named = !src.is_from_me && !info.push_name.is_empty();
    let name = named.then(|| Incoming::OwnName {
        id: id_of(&src.sender),
        name: info.push_name.clone(),
    });
    other_form(src).into_iter().chain(name).collect()
}

/// The LID and the phone number of a person, so their chat is not split in two.
fn other_form(src: &MessageSource) -> Option<Incoming> {
    let other = match (src.is_group, src.is_from_me) {
        (true, _) => None,
        (false, true) => src.recipient_alt.as_ref(),
        (false, false) => src.sender_alt.as_ref(),
    };
    let (chat, other) = (id_of(&src.chat), id_of(other?));
    same_person(&chat, &other).or_else(|| same_person(&other, &chat))
}

/// A received message with only its text.
fn message_of(info: &MessageInfo, text: String) -> Message {
    let src = &info.source;
    Message {
        id: info.id.clone(),
        from_me: src.is_from_me,
        sender_id: src.is_group.then(|| id_of(&src.sender)),
        sender_name: (src.is_group && !info.push_name.is_empty()).then(|| info.push_name.clone()),
        text,
        ts: info.timestamp.timestamp(),
        ..Default::default()
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/adapters/whatsapp/messages.rs"]
mod tests;
