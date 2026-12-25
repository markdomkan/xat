//! Between what is saved and the types of the domain. Each one names every field, so the compiler
//! says when a new one is not saved.

use super::{
    AccountRecord, ChatRecord, EarlyReactionRecord, KindRecord, LinkRecord, MediaRecord,
    MessageRecord, MuteRecord, OldChat, OldFile, QuoteRecord, ReactionRecord, UnsentReadRecord,
};
use crate::domain::{
    Chat, Chats, Completed, EarlyReaction, LinkPreview, Media, Message, Mute, People, Quote,
    Reaction, UnsentRead,
};
use std::collections::HashMap;

/// Converts each one of a collection.
fn all<A: Into<B>, B, From: IntoIterator<Item = A>, To: FromIterator<B>>(items: From) -> To {
    items.into_iter().map(Into::into).collect()
}

fn by_id<A: Into<B>, B>(items: HashMap<String, A>) -> HashMap<String, B> {
    let convert = |(id, item): (String, A)| (id, item.into());
    items.into_iter().map(convert).collect()
}

impl From<AccountRecord> for Chats {
    fn from(saved: AccountRecord) -> Self {
        Self {
            people: People {
                names: saved.names,
                aliases: saved.lid_to_pn,
                me: saved.me,
            },
            mutes: by_id(saved.mutes),
            mutes_synced: saved.mutes_synced,
            read_elsewhere: saved.read_elsewhere,
            unsent_reads: all(saved.unsent_reads),
            early_reactions: all(saved.early_reactions),
            ..Default::default()
        }
    }
}

impl From<&Chats> for AccountRecord {
    fn from(chats: &Chats) -> Self {
        Self {
            names: chats.people.names.clone(),
            lid_to_pn: chats.people.aliases.clone(),
            me: chats.people.me.clone(),
            mutes: by_id(chats.mutes.clone()),
            mutes_synced: chats.mutes_synced,
            read_elsewhere: chats.read_elsewhere.clone(),
            unsent_reads: all(chats.unsent_reads.clone()),
            early_reactions: all(chats.early_reactions.clone()),
        }
    }
}

impl From<OldFile> for Chats {
    fn from(saved: OldFile) -> Self {
        let chat = |old: OldChat| Chat {
            messages: all(old.messages),
            ..old.chat.into()
        };
        Self {
            chats: saved.chats.into_values().map(chat).collect(),
            ..saved.account.into()
        }
    }
}

/// Without its messages.
impl From<ChatRecord> for Chat {
    fn from(saved: ChatRecord) -> Self {
        Self {
            id: saved.jid,
            name: saved.name,
            messages: Vec::new(),
            unread: saved.unread,
            last_ts: saved.last_ts,
            read_until: saved.read_until,
            completed: Completed {
                quotes: saved.quotes_synced,
                links: saved.links_synced,
                times: saved.times_synced,
                reactions: saved.reactions_synced,
                mentions: saved.mentions_synced,
            },
        }
    }
}

impl From<&Chat> for ChatRecord {
    fn from(chat: &Chat) -> Self {
        Self {
            jid: chat.id.clone(),
            name: chat.name.clone(),
            unread: chat.unread,
            last_ts: chat.last_ts,
            quotes_synced: chat.completed.quotes,
            links_synced: chat.completed.links,
            times_synced: chat.completed.times,
            reactions_synced: chat.completed.reactions,
            mentions_synced: chat.completed.mentions,
            read_until: chat.read_until,
        }
    }
}

impl From<MessageRecord> for Message {
    fn from(saved: MessageRecord) -> Self {
        // Older versions kept them in the deleted messages.
        let is_shown = !saved.deleted;
        Self {
            id: saved.id,
            from_me: saved.from_me,
            sender_id: saved.sender_jid,
            sender_name: saved.sender,
            text: saved.text,
            mentions: saved.mentions,
            ts: saved.ts,
            media: saved.media.map(Into::into),
            edited: saved.edited,
            deleted: saved.deleted,
            waiting: saved.waiting,
            quote: saved.quote.filter(|_| is_shown).map(Into::into),
            link: saved.link.filter(|_| is_shown).map(Into::into),
            reactions: all(saved.reactions),
        }
    }
}

impl From<Message> for MessageRecord {
    fn from(value: Message) -> Self {
        Self {
            id: value.id,
            from_me: value.from_me,
            sender_jid: value.sender_id,
            sender: value.sender_name,
            text: value.text,
            mentions: value.mentions,
            ts: value.ts,
            media: value.media.map(Into::into),
            edited: value.edited,
            deleted: value.deleted,
            waiting: value.waiting,
            quote: value.quote.map(Into::into),
            link: value.link.map(Into::into),
            reactions: all(value.reactions),
        }
    }
}

impl From<MediaRecord> for Media {
    fn from(saved: MediaRecord) -> Self {
        Self {
            kind: saved.kind.0,
            mime: saved.mime,
            file_name: saved.file_name,
            size: saved.size,
            width: saved.width,
            height: saved.height,
            seconds: saved.seconds,
            source: saved.proto,
            thumb: saved.thumb,
            local: saved.local,
            transcript: saved.transcript,
        }
    }
}

impl From<Media> for MediaRecord {
    fn from(value: Media) -> Self {
        Self {
            kind: KindRecord(value.kind),
            mime: value.mime,
            file_name: value.file_name,
            size: value.size,
            width: value.width,
            height: value.height,
            seconds: value.seconds,
            proto: value.source,
            thumb: value.thumb,
            local: value.local,
            transcript: value.transcript,
        }
    }
}

impl From<QuoteRecord> for Quote {
    fn from(saved: QuoteRecord) -> Self {
        Self {
            id: saved.id,
            sender_id: saved.sender_jid,
            text: saved.text,
            mentions: saved.mentions,
            kind: saved.kind.map(|kind| kind.0),
            seconds: saved.seconds,
            file_name: saved.file_name,
            thumb: saved.thumb,
        }
    }
}

impl From<Quote> for QuoteRecord {
    fn from(value: Quote) -> Self {
        Self {
            id: value.id,
            sender_jid: value.sender_id,
            text: value.text,
            mentions: value.mentions,
            kind: value.kind.map(KindRecord),
            seconds: value.seconds,
            file_name: value.file_name,
            thumb: value.thumb,
        }
    }
}

impl From<LinkRecord> for LinkPreview {
    fn from(saved: LinkRecord) -> Self {
        Self {
            url: saved.url,
            title: saved.title,
            description: saved.description,
            thumb: saved.thumb,
            wide: saved.wide,
        }
    }
}

impl From<LinkPreview> for LinkRecord {
    fn from(value: LinkPreview) -> Self {
        Self {
            url: value.url,
            title: value.title,
            description: value.description,
            thumb: value.thumb,
            wide: value.wide,
        }
    }
}

impl From<ReactionRecord> for Reaction {
    fn from(saved: ReactionRecord) -> Self {
        Self {
            sender_id: saved.sender_jid,
            emoji: saved.emoji,
            ts: saved.ts,
        }
    }
}

impl From<Reaction> for ReactionRecord {
    fn from(value: Reaction) -> Self {
        Self {
            sender_jid: value.sender_id,
            emoji: value.emoji,
            ts: value.ts,
        }
    }
}

impl From<EarlyReactionRecord> for EarlyReaction {
    fn from(saved: EarlyReactionRecord) -> Self {
        Self {
            chat: saved.chat,
            id: saved.id,
            reaction: saved.reaction.into(),
        }
    }
}

impl From<EarlyReaction> for EarlyReactionRecord {
    fn from(value: EarlyReaction) -> Self {
        Self {
            chat: value.chat,
            id: value.id,
            reaction: value.reaction.into(),
        }
    }
}

impl From<UnsentReadRecord> for UnsentRead {
    fn from(saved: UnsentReadRecord) -> Self {
        Self {
            chat: saved.chat,
            id: saved.id,
            sender: saved.sender,
        }
    }
}

impl From<UnsentRead> for UnsentReadRecord {
    fn from(value: UnsentRead) -> Self {
        Self {
            chat: value.chat,
            id: value.id,
            sender: value.sender,
        }
    }
}

impl From<MuteRecord> for Mute {
    fn from(saved: MuteRecord) -> Self {
        Self {
            until: saved.until,
            changed: saved.changed,
        }
    }
}

impl From<Mute> for MuteRecord {
    fn from(value: Mute) -> Self {
        Self {
            until: value.until,
            changed: value.changed,
        }
    }
}
