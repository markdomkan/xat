//! The messages of a chat.

use super::XatCore;
use super::chats::avatar;
use super::composer::MentionItem;
use super::links::LinkItem;
use super::media::{MediaItem, MediaType};
use super::reactions::{ReactionItem, reaction_items};
use crate::application::AppState;
use crate::application::accounts::Account;
use crate::application::commands::Command;
use crate::application::messages::reference;
use crate::domain::{Author, Mention, Message, Quote, person_color};
use crate::texts::{TextKey, localized, shown};

/// How many the apps show of each chat.
const MAX_MESSAGES: usize = 400;

#[derive(uniffi::Record, Clone)]
pub struct MessageItem {
    pub id: String,
    pub from_me: bool,
    pub sender_name: Option<String>,
    /// Who wrote it, in groups.
    pub sender_id: Option<String>,
    /// Colour of the sender's name, as 0xRRGGBB.
    pub sender_color: u32,
    pub sender_avatar_path: Option<String>,
    pub text: String,
    /// The people tagged in `text`.
    pub mentions: Vec<MentionItem>,
    /// One line for the reply bar: the first line of the text, or what kind of media it is.
    pub summary: String,
    pub ts: i64,
    pub edited: bool,
    pub deleted: bool,
    pub sending: bool,
    pub media: Option<MediaItem>,
    pub can_reply: bool,
    pub can_edit: bool,
    pub can_delete_for_everyone: bool,
    /// The message this one replies to.
    pub quote: Option<QuoteItem>,
    /// Preview card of a link in the text.
    pub link: Option<LinkItem>,
    pub can_react: bool,
    /// Grouped by emoji, the most used first.
    pub reactions: Vec<ReactionItem>,
}

#[derive(uniffi::Record, Clone, PartialEq)]
pub struct QuoteItem {
    /// Id of the quoted message; scroll to it when it is loaded.
    pub id: String,
    pub from_me: bool,
    /// "You" for our own messages.
    pub sender_name: String,
    /// Colour of the sender's name, as 0xRRGGBB.
    pub sender_color: u32,
    /// Text, caption, or a label such as "📷 Photo".
    pub text: String,
    pub media: Option<MediaType>,
    pub thumb_path: Option<String>,
}

/// Who wrote a message, as the apps show it. Without a name if there is nothing to tell apart.
struct Sender {
    /// As the channel knows them.
    id: Option<String>,
    name: Option<String>,
    color: u32,
}

impl Sender {
    fn of(st: &AppState, chat: &str, message: &Message) -> Self {
        if message.from_me || !st.data.is_group(chat) {
            return Self {
                id: None,
                name: None,
                color: person_color(chat),
            };
        }
        let id = message.sender_id.as_ref();
        let id = id.map(|id| st.data.people.canonical(id));
        let name = st.data.sender_name(message);
        Self {
            color: person_color(id.as_ref().unwrap_or(&name)),
            id,
            name: Some(name),
        }
    }
}

impl From<Mention> for MentionItem {
    fn from(mention: Mention) -> Self {
        Self {
            id: mention.id,
            name: mention.name,
        }
    }
}

/// Who wrote a quoted message and what to show for it.
pub fn quote_item(st: &AppState, chat: &str, quote: &Quote) -> QuoteItem {
    let (from_me, sender_name, color_key) = match st.data.quoted_author(chat, quote) {
        Author::Me => (true, localized(TextKey::You), "me".to_string()),
        Author::Other { id, name } => (false, name.clone(), id.unwrap_or(name)),
    };
    let text = if quote.text.is_empty() {
        quote.media_label().unwrap_or_default()
    } else {
        shown(&st.data.readable(&quote.text, &quote.mentions))
    };
    QuoteItem {
        id: quote.id.clone(),
        from_me,
        sender_name,
        sender_color: person_color(&color_key),
        text,
        media: quote.kind.map(Into::into),
        thumb_path: quote.thumb.clone(),
    }
}

impl XatCore {
    fn message_item(
        &self,
        account: &Account,
        st: &AppState,
        chat: &str,
        message: &Message,
    ) -> MessageItem {
        let sender = Sender::of(st, chat, message);
        let named = st.data.named(message);
        let mentions = st.data.mentioned(&message.mentions);
        let media = message.media.as_ref();
        let (can, now) = (account.features, st.now());
        MessageItem {
            id: message.id.clone(),
            from_me: message.from_me,
            sender_name: sender.name,
            sender_color: sender.color,
            sender_avatar_path: sender.id.as_ref().and_then(|id| avatar(st, id)),
            sender_id: sender.id.map(|id| account.key(&id)),
            text: shown(&named.text),
            mentions: mentions.into_iter().map(Into::into).collect(),
            summary: named.headline(),
            ts: message.ts,
            edited: message.edited,
            deleted: message.deleted,
            sending: message.is_sending(),
            media: media.map(|media| self.media_item(account, st, &message.id, media)),
            can_reply: message.can_reply(),
            can_edit: can.edit_window.is_some_and(|w| message.can_edit(now, w)),
            can_delete_for_everyone: can
                .deletion_window
                .is_some_and(|window| message.can_delete_for_everyone(now, window)),
            quote: message.quote.as_ref().map(|q| quote_item(st, chat, q)),
            link: message.link.as_ref().map(Into::into),
            can_react: can.reactions && message.can_react(),
            reactions: reaction_items(st, message),
        }
    }
}

#[uniffi::export]
impl XatCore {
    pub fn messages(&self, chat: String) -> Vec<MessageItem> {
        let Some((account, id)) = self.find(&chat) else {
            return vec![];
        };
        let st = account.state();
        let Some(chat) = st.data.chats.get(id) else {
            return vec![];
        };
        let start = chat.messages.len().saturating_sub(MAX_MESSAGES);
        chat.messages[start..]
            .iter()
            .map(|message| self.message_item(account, &st, id, message))
            .collect()
    }

    pub fn delete_for_everyone(&self, chat: String, id: String) {
        if let Some((account, chat)) = self.find(&chat) {
            let chat = chat.to_string();
            account.send(Command::DeleteForEveryone { chat, id });
        }
    }

    pub fn delete_for_me(&self, chat: String, id: String) {
        let Some((account, chat)) = self.find(&chat) else {
            return;
        };
        let st = account.state();
        if let Some(message) = st.data.message(chat, &id) {
            let message = reference(&st, chat, message);
            account.send(Command::DeleteForMe { message });
        }
    }
}
