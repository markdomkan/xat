//! What the body of a message says: its text, its media, what it answers and who it mentions.

use crate::adapters::images::is_wide;
use crate::adapters::whatsapp::ids::strip_device;
use crate::adapters::whatsapp::media::{self, Thumbnails};
use crate::domain::{LinkPreview, Media, Message, Quote};
use crate::texts::{TextKey, localized};
use whatsapp_rust::prelude::*;

/// Body text and media for a message, or `None` for messages that should not
/// be shown as a bubble (protocol/control messages, etc.).
pub fn content(
    message: &wa::Message,
    id: &str,
    thumbnails: &Thumbnails,
) -> Option<(String, Option<Media>)> {
    if let Some((media, caption)) = media::extract(message, id, thumbnails) {
        return Some((caption, Some(media)));
    }
    if let Some(t) = message.text_content() {
        return Some((t.to_string(), None));
    }
    let base = message.get_base_message();
    if base.location_message.is_set() || base.live_location_message.is_set() {
        return Some(("📍 Location".into(), None));
    }
    let contact = base.contact_message.as_option()?;
    let name = contact.display_name.clone();
    let name = name.unwrap_or_else(|| localized(TextKey::Contact));
    Some((format!("👤 {name}"), None))
}

/// What goes beside the body of a message: what it answers and who it mentions.
fn context_of(message: &wa::Message) -> Option<&wa::ContextInfo> {
    let base = message.get_base_message();
    macro_rules! ctx {
        ($($field:ident),+) => {{
            let mut found: Option<&wa::ContextInfo> = None;
            $(
                if found.is_none()
                    && let Some(m) = base.$field.as_option()
                    && let Some(c) = m.context_info.as_option()
                {
                    found = Some(c);
                }
            )+
            found
        }};
    }
    ctx!(
        extended_text_message,
        image_message,
        video_message,
        ptv_message,
        audio_message,
        document_message,
        sticker_message,
        location_message,
        live_location_message,
        contact_message,
        contacts_array_message
    )
}

pub fn mentions_of(message: &wa::Message) -> Vec<String> {
    let jids = context_of(message).map(|c| c.mentioned_jid.as_slice());
    jids.unwrap_or_default()
        .iter()
        .map(|j| strip_device(j))
        .collect()
}

/// The message a reply quotes.
pub fn quote_of(message: &wa::Message, id: &str, thumbnails: &Thumbnails) -> Option<Quote> {
    let ctx = context_of(message)?;
    let quoted_id = ctx.stanza_id.clone().filter(|s| !s.is_empty())?;
    let quoted = ctx.quoted_message.as_option()?;
    // Thumbnails of quoted media are saved under the reply's id.
    let (text, media) = content(quoted, &format!("{id}.quote"), thumbnails).unwrap_or_default();
    let sender = ctx.participant.as_deref().filter(|s| !s.is_empty());
    let quoted = Message {
        id: quoted_id,
        text,
        mentions: mentions_of(quoted),
        media,
        ..Default::default()
    };
    Some(Quote::of(&quoted, sender.map(strip_device)))
}

/// The link preview card the sender attached to a text message, if any.
pub fn link_of(message: &wa::Message, id: &str, thumbnails: &Thumbnails) -> Option<LinkPreview> {
    let m = message
        .get_base_message()
        .extended_text_message
        .as_option()?;
    let clean = |s: &Option<String>| s.as_deref().unwrap_or_default().trim().to_string();
    let url = clean(&m.matched_text);
    let (title, description) = (clean(&m.title), clean(&m.description));
    // A bare link with nothing to show (the sender's app had no preview).
    if url.is_empty() || (title.is_empty() && description.is_empty()) {
        return None;
    }
    let thumb = thumbnails.save(&format!("{id}.link"), m.jpeg_thumbnail.as_deref(), "jpg");
    let wide = thumb
        .as_ref()
        .and_then(|p| image::image_dimensions(p).ok())
        .is_some_and(|(w, h)| is_wide(w, h));
    Some(LinkPreview {
        url,
        title,
        description,
        thumb,
        wide,
    })
}
