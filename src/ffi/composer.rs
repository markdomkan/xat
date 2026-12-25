//! Writing: what the composer suggests and what it sends.

use super::XatCore;
use super::chats::avatar;
use super::links::LinkItem;
use crate::application::AppState;
use crate::application::accounts::Account;
use crate::application::commands::{Command, Draft};
use crate::application::mentions::{self, Candidate};
use crate::application::previews::{self, Preview};
use crate::domain::{Mention, encode, first_link, person_color};
use std::path::PathBuf;

/// A person tagged with `@` in a text; the text shows `@` followed by `name`.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct MentionItem {
    pub id: String,
    pub name: String,
}

/// A participant that can be tagged.
#[derive(uniffi::Record, Clone, PartialEq)]
pub struct MentionCandidate {
    pub id: String,
    pub name: String,
    /// Their number, empty when unknown or already the name.
    pub number: String,
    /// Colour of the person, as 0xRRGGBB.
    pub color: u32,
    pub avatar_path: Option<String>,
    /// Who they are for `request_avatar`.
    pub avatar_id: String,
}

/// Who fits the `@` being typed.
#[derive(uniffi::Record, Clone, PartialEq)]
pub struct MentionSuggestions {
    /// Where the `@` is, in UTF-16 units.
    pub start: u32,
    pub people: Vec<MentionCandidate>,
}

/// The link preview shown above the composer.
#[derive(uniffi::Record, Clone, PartialEq)]
pub struct DraftLink {
    /// The link as written in the draft; pass it back to dismiss the card.
    pub link: String,
    pub loading: bool,
    pub preview: Option<LinkItem>,
}

/// What the composer holds, as it is sent.
fn draft(
    account: &Account,
    chat: &str,
    text: &str,
    mentions: Vec<MentionItem>,
    reply_to: Option<String>,
) -> Draft {
    let ids = account.state().data.ids;
    let picked = mentions.into_iter().map(|m| Mention {
        tag: ids.tag(&m.id).to_string(),
        id: m.id,
        name: m.name,
    });
    let (text, mentions) = encode(text.trim(), &picked.collect::<Vec<_>>());
    Draft {
        chat: chat.to_string(),
        text,
        mentions,
        reply_to,
    }
}

fn candidate(account: &Account, st: &AppState, person: Candidate) -> MentionCandidate {
    MentionCandidate {
        color: person_color(&person.person),
        avatar_path: avatar(st, &person.person),
        avatar_id: account.key(&person.person),
        id: person.id,
        name: person.name,
        number: person.number,
    }
}

#[uniffi::export]
impl XatCore {
    /// Who can be tagged by the `@` being typed before `cursor` (in UTF-16 units) in a group.
    pub fn mention_suggestions(
        &self,
        chat: String,
        text: String,
        cursor: u32,
    ) -> Option<MentionSuggestions> {
        let (account, chat) = self.find(&chat)?;
        let st = account.state();
        let (start, people) = mentions::suggestions(&st, chat, &text, cursor as usize)?;
        let people = people.into_iter().map(|p| candidate(account, &st, p));
        Some(MentionSuggestions {
            start: start as u32,
            people: people.collect(),
        })
    }

    /// Preview card for the first link in a draft for this chat. With `fetch`, starts building it
    /// when it is new (call that after a pause in typing, not on every key); without, only reports
    /// what is known. `None` when there is no link or the page has nothing to show.
    pub fn composer_link(&self, chat: String, text: String, fetch: bool) -> Option<DraftLink> {
        let (account, _) = self.find(&chat)?;
        let link = first_link(&text)?.to_string();
        let mut st = account.state();
        if fetch && previews::claim(&mut st, &link) {
            account.send(Command::FetchPreview { link: link.clone() });
        }
        let preview = match st.previews.get(&link)? {
            Preview::Loading => None,
            Preview::Ready(card) => Some(LinkItem::from(&card.preview)),
            Preview::None => return None,
        };
        Some(DraftLink {
            link,
            loading: preview.is_none(),
            preview,
        })
    }

    /// Send text, optionally as a reply to the message `reply_to`. With `link_preview`, the
    /// first link gets its preview card (the one `composer_link` showed; built now if needed).
    pub fn send_text(
        &self,
        chat: String,
        text: String,
        mentions: Vec<MentionItem>,
        reply_to: Option<String>,
        link_preview: bool,
    ) {
        let Some((account, chat)) = self.find(&chat) else {
            return;
        };
        let draft = draft(account, chat, &text, mentions, reply_to);
        if !draft.text.is_empty() {
            account.send(Command::Send {
                draft,
                preview: link_preview,
            });
        }
    }

    /// Send files; the caption and the reply quote go on the first one.
    pub fn send_files(
        &self,
        chat: String,
        paths: Vec<String>,
        caption: String,
        mentions: Vec<MentionItem>,
        reply_to: Option<String>,
    ) {
        let Some((account, chat)) = self.find(&chat) else {
            return;
        };
        let mut caption = draft(account, chat, &caption, mentions, reply_to);
        for path in paths {
            let without_caption = Draft {
                chat: chat.to_string(),
                ..Default::default()
            };
            account.send(Command::SendFile {
                path: PathBuf::from(path),
                caption: std::mem::replace(&mut caption, without_caption),
            });
        }
    }

    pub fn edit_message(&self, chat: String, id: String, text: String, mentions: Vec<MentionItem>) {
        let Some((account, chat)) = self.find(&chat) else {
            return;
        };
        let draft = draft(account, chat, &text, mentions, None);
        if !draft.text.is_empty() {
            account.send(Command::Edit { id, draft });
        }
    }
}
