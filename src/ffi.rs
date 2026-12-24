//! Swift-facing API (UniFFI). The UI pulls snapshots (`chats`, `messages`, …)
//! and the core calls `CoreListener::on_change` whenever something changed.

use crate::adapters::files::DiskFiles;
use crate::adapters::player::AudioPlayer;
use crate::adapters::storage::JsonChats;
use crate::adapters::web::WebPreviews;
use crate::adapters::{audio, whatsapp};
use crate::application::commands::{Command, Context, Notify, Shared};
use crate::application::mentions;
use crate::application::opening::{self, AfterDownload};
use crate::application::ports::HistoryAnchor;
use crate::application::previews::{self, Preview};
use crate::application::reactions;
use crate::application::{AppState, Avatar, Status};
use crate::domain::{
    LinkPreview, Media, MediaKind, Mention, Msg, QUICK_REACTIONS, Quote, emoji_sections, encode,
    group_reactions, is_media_placeholder, media_label, person_color,
};
use crate::texts::{TextKey, localized, localized_with, shown};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::UnboundedSender;

const MAX_MESSAGES: usize = 400;
const PREVIEW_ID: &str = "__voice_preview__";

#[uniffi::export(callback_interface)]
pub trait CoreListener: Send + Sync {
    /// Something changed; refresh whatever is on screen. Called from a background thread.
    fn on_change(&self);
}

#[derive(uniffi::Enum, Clone, PartialEq)]
pub enum CoreStatus {
    Starting,
    /// `expires_at` is a Unix time in seconds.
    Qr {
        code: String,
        expires_at: i64,
    },
    QrExpired,
    Syncing,
    Connected,
    Disconnected {
        message: String,
    },
    LoggedOut,
}

#[derive(uniffi::Enum, Clone, Copy, PartialEq)]
pub enum MediaType {
    Image,
    Video,
    Gif,
    Audio,
    Voice,
    Document,
    Sticker,
}

#[derive(uniffi::Record, Clone)]
pub struct ChatItem {
    pub jid: String,
    pub name: String,
    pub preview: String,
    pub last_ts: i64,
    pub unread: u32,
    pub avatar_path: Option<String>,
    pub is_group: bool,
}

#[derive(uniffi::Record, Clone)]
pub struct ChatHeader {
    pub name: String,
    pub subtitle: String,
    pub avatar_path: Option<String>,
    pub is_group: bool,
}

#[derive(uniffi::Record, Clone)]
pub struct MediaItem {
    pub kind: MediaType,
    pub file_name: Option<String>,
    pub size: u64,
    pub width: u32,
    pub height: u32,
    pub seconds: u32,
    pub thumb_path: Option<String>,
    /// Amplitude levels (0..=100) for audio; empty when unknown.
    pub waveform: Vec<u8>,
    pub local_path: Option<String>,
    pub downloading: bool,
    /// Downloading, but waiting for the phone to upload expired media again.
    pub asking_phone: bool,
    pub failed: bool,
}

/// A person tagged with `@` in a text; the text shows `@` followed by `name`.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct MentionItem {
    pub jid: String,
    pub name: String,
}

/// A participant that can be tagged.
#[derive(uniffi::Record, Clone, PartialEq)]
pub struct MentionCandidate {
    pub jid: String,
    pub name: String,
    /// Their number, empty when unknown or already the name.
    pub number: String,
    /// Colour of the person, as 0xRRGGBB.
    pub color: u32,
    pub avatar_path: Option<String>,
    /// Their jid for `request_avatar`.
    pub avatar_jid: String,
}

/// Who fits the `@` being typed.
#[derive(uniffi::Record, Clone, PartialEq)]
pub struct MentionSuggestions {
    /// Where the `@` is, in UTF-16 units.
    pub start: u32,
    pub people: Vec<MentionCandidate>,
}

#[derive(uniffi::Record, Clone)]
pub struct MessageItem {
    pub id: String,
    pub from_me: bool,
    pub sender_name: Option<String>,
    /// Canonical jid of the sender in group chats (phone-number form when known).
    pub sender_jid: Option<String>,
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

/// The people who reacted to a message with the same emoji.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct ReactionItem {
    pub emoji: String,
    /// We are one of them.
    pub mine: bool,
    /// "You" for us.
    pub names: Vec<String>,
}

/// A section of the list of emojis.
#[derive(uniffi::Record, Clone)]
pub struct EmojiGroup {
    pub name: String,
    pub emojis: Vec<EmojiItem>,
}

#[derive(uniffi::Record, Clone)]
pub struct EmojiItem {
    pub emoji: String,
    pub name: String,
}

/// A message to tell the user about.
#[derive(uniffi::Record, Clone, PartialEq)]
pub struct NotificationItem {
    /// The chat to open when the user clicks it.
    pub jid: String,
    /// Id of the message.
    pub id: String,
    pub chat_name: String,
    /// Who wrote it, in groups.
    pub sender: Option<String>,
    pub text: String,
}

/// What to change in the notifications of the system: first remove, then show.
#[derive(uniffi::Record, Clone, Default)]
pub struct NotificationChanges {
    /// Chats that were read.
    pub remove: Vec<String>,
    pub show: Vec<NotificationItem>,
}

/// A downloaded file the app has to open.
#[derive(uniffi::Record, Clone)]
pub struct FileItem {
    pub path: String,
    pub kind: MediaType,
}

#[derive(uniffi::Record, Clone, PartialEq)]
pub struct LinkItem {
    /// Absolute URL to open (`https://` added when the text had none).
    pub url: String,
    /// Host shown under the title, without `www.`.
    pub domain: String,
    pub title: String,
    pub description: String,
    pub thumb_path: Option<String>,
    /// The thumbnail is landscape: show it as a banner above the title.
    pub thumb_wide: bool,
}

/// The link preview shown above the composer.
#[derive(uniffi::Record, Clone, PartialEq)]
pub struct DraftLink {
    /// The link as written in the draft; pass it back to dismiss the card.
    pub link: String,
    pub loading: bool,
    pub preview: Option<LinkItem>,
}

fn link_item(l: &LinkPreview) -> LinkItem {
    let url = if l.url.contains("://") {
        l.url.clone()
    } else {
        format!("https://{}", l.url)
    };
    let host = url.split("://").nth(1).unwrap_or_default();
    let host = host.split(['/', '?', '#']).next().unwrap_or_default();
    let host = host.rsplit('@').next().unwrap_or_default();
    let domain = host.strip_prefix("www.").unwrap_or(host).to_lowercase();
    LinkItem {
        url,
        domain,
        title: l.title.clone(),
        description: l.description.clone(),
        thumb_path: l.thumb.clone(),
        thumb_wide: l.wide,
    }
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

#[derive(uniffi::Record, Clone, Default)]
pub struct PlaybackState {
    pub playing_id: Option<String>,
    pub paused: bool,
    pub position: f64,
    pub duration: f64,
}

#[derive(uniffi::Record, Clone, Default)]
pub struct RecordingState {
    /// A voice note is being composed (recording or paused).
    pub active: bool,
    pub paused: bool,
    pub seconds: f64,
    /// Microphone level 0..1 while recording.
    pub level: f32,
}

enum Voice {
    Recording {
        rec: audio::Recorder,
        prior: Vec<f32>,
        rate: u32,
    },
    Paused {
        samples: Vec<f32>,
        rate: u32,
    },
}

#[derive(uniffi::Object)]
pub struct WaCore {
    state: Shared,
    tx: UnboundedSender<Command>,
    player: Arc<AudioPlayer>,
    notify: Notify,
    voice: Mutex<Option<Voice>>,
    /// Waveforms by message id, decoded once from the message or the file.
    waveforms: Mutex<HashMap<String, Vec<u8>>>,
    /// Chats whose old placeholder media we already asked the phone for.
    repaired: Mutex<std::collections::HashSet<String>>,
}

fn kind(k: MediaKind) -> MediaType {
    match k {
        MediaKind::Image => MediaType::Image,
        MediaKind::Video => MediaType::Video,
        MediaKind::Gif => MediaType::Gif,
        MediaKind::Audio => MediaType::Audio,
        MediaKind::Voice => MediaType::Voice,
        MediaKind::Document => MediaType::Document,
        MediaKind::Sticker => MediaType::Sticker,
    }
}

fn anchor_at(m: &Msg) -> HistoryAnchor {
    HistoryAnchor {
        id: m.id.clone(),
        from_me: m.from_me,
        ts: m.ts,
    }
}

fn avatar(st: &AppState, jid: &str) -> Option<String> {
    match st.avatars.get(jid) {
        Some(Avatar::Path(p)) => Some(p.clone()),
        _ => None,
    }
}

fn header(st: &AppState, jid: &str) -> ChatHeader {
    let name = st.data.display_name(jid);
    let group = st.data.is_group(jid);
    let subtitle = if group {
        localized(TextKey::Group)
    } else if st.is_online(jid) {
        localized(TextKey::Online)
    } else {
        st.data.ids.label(jid)
    };
    ChatHeader {
        subtitle: if subtitle == name {
            String::new()
        } else {
            subtitle
        },
        avatar_path: avatar(st, jid),
        is_group: group,
        name,
    }
}

/// Who wrote a quoted message and what to show for it.
fn quote_item(st: &AppState, chat_jid: &str, q: &Quote) -> QuoteItem {
    let original = st
        .data
        .chats
        .get(chat_jid)
        .and_then(|c| c.messages.iter().rev().find(|m| m.id == q.id));
    let sender = q.sender_jid.as_deref().map(|s| st.data.canonical(s));
    let is_me = |j: &str| {
        st.data
            .me
            .iter()
            .any(|m| m == j || st.data.canonical(m) == j)
    };
    let from_me = match (original, &sender) {
        (Some(o), _) => o.from_me,
        (None, Some(s)) => is_me(s) || q.sender_jid.as_deref().is_some_and(is_me),
        (None, None) => false,
    };
    let (sender_name, sender_key) = if from_me {
        (localized(TextKey::You), "me".to_string())
    } else if st.data.is_group(chat_jid) {
        let key = sender.clone().or_else(|| {
            original.and_then(|o| o.sender_jid.as_deref().map(|s| st.data.canonical(s)))
        });
        let name = key
            .as_ref()
            .and_then(|k| st.data.names.get(k).cloned())
            .or_else(|| original.and_then(|o| o.sender.clone()))
            .or_else(|| key.as_deref().map(|k| st.data.ids.label(k)))
            .unwrap_or_default();
        (name.clone(), key.unwrap_or(name))
    } else {
        (st.data.display_name(chat_jid), chat_jid.to_string())
    };
    let label = q
        .kind
        .map(|k| media_label(k, q.seconds, q.file_name.as_deref()));
    let text = if q.text.is_empty() {
        label.unwrap_or_default()
    } else {
        shown(&st.data.readable(&q.text, &q.mentions))
    };
    QuoteItem {
        id: q.id.clone(),
        from_me,
        sender_name,
        sender_color: person_color(&sender_key),
        text,
        media: q.kind.map(kind),
        thumb_path: q.thumb.clone(),
    }
}

fn reaction_items(st: &AppState, m: &Msg) -> Vec<ReactionItem> {
    let name = |person: &Option<&str>| match person {
        Some(jid) => st.data.display_name(&st.data.canonical(jid)),
        None => localized(TextKey::You),
    };
    group_reactions(&m.reactions)
        .iter()
        .map(|g| ReactionItem {
            emoji: g.emoji.to_string(),
            mine: g.people.contains(&None),
            names: g.people.iter().map(name).collect(),
        })
        .collect()
}

impl WaCore {
    fn with_file(&self, chat: String, id: String, what: AfterDownload) {
        let mut st = self.state.lock().unwrap();
        let download = opening::request(&mut st, self.player.as_ref(), &chat, &id, what);
        drop(st);
        if download {
            let _ = self.tx.send(Command::Download { chat, id });
        }
        (self.notify)();
    }

    fn is_playing(&self, id: &str) -> bool {
        self.player.now().id.as_deref() == Some(id)
    }

    /// Messages saved by early versions only have a text placeholder for their media. Ask the
    /// phone to resend the stretch of history that contains them (once per chat per session);
    /// the copies arrive as a history sync and fill in the media.
    fn repair_old_media(&self, jid: &str) {
        if !self.repaired.lock().unwrap().insert(jid.to_string()) {
            return;
        }
        let st = self.state.lock().unwrap();
        let Some(chat) = st.data.chats.get(jid) else {
            return;
        };
        let msgs = &chat.messages;
        let broken: Vec<usize> = msgs
            .iter()
            .enumerate()
            .filter(|(_, m)| {
                m.media.is_none() && m.has_server_id() && is_media_placeholder(&m.text)
            })
            .map(|(i, _)| i)
            .collect();
        let (Some(&oldest), Some(&newest)) = (broken.first(), broken.last()) else {
            return;
        };
        // Anchor on the message just after the newest placeholder and walk back in pages.
        const PAGE: usize = 50;
        let mut anchor = (newest + 1).min(msgs.len() - 1);
        let mut requests = 0;
        while requests < 20 {
            let a = &msgs[anchor];
            let _ = self.tx.send(Command::FetchHistory {
                chat: jid.to_string(),
                anchor: anchor_at(a),
                count: PAGE as i32,
            });
            requests += 1;
            if anchor <= oldest || anchor < PAGE {
                break;
            }
            anchor -= PAGE;
        }
        log::info!(
            "requested {requests} history page(s) to restore {} old media message(s)",
            broken.len()
        );
    }

    /// The text as it is sent and the people it mentions, from what the composer says.
    fn encode_mentions(&self, text: &str, mentions: Vec<MentionItem>) -> (String, Vec<String>) {
        let ids = self.state.lock().unwrap().data.ids;
        let picked: Vec<Mention> = mentions
            .into_iter()
            .map(|m| Mention {
                tag: ids.tag(&m.jid).to_string(),
                jid: m.jid,
                name: m.name,
            })
            .collect();
        encode(text.trim(), &picked)
    }

    /// Messages saved before replies, link previews and reactions were supported have none, and our own
    /// ones had the time of this computer's clock, which may be wrong. Ask the
    /// phone once per chat to resend the recent history; the copies fill them in (see `push_message`).
    fn sync_quotes(&self, jid: &str) {
        let mut st = self.state.lock().unwrap();
        if !matches!(st.status, Status::Connected) {
            return;
        }
        let group = st.data.is_group(jid);
        let Some(chat) = st.data.chats.get_mut(jid) else {
            return;
        };
        // Link previews came later: chats saved before then only need the resend if a
        // recent message has a link.
        let needs_links =
            !chat.links_synced
                && chat.messages.iter().rev().take(100).any(|m| {
                    m.link.is_none() && (m.text.contains("http") || m.text.contains("www."))
                });
        chat.links_synced = true;
        // The newest message is not resent, so wait until it is one we received: those always
        // have the right time.
        let needs_times = !chat.times_synced && chat.messages.last().is_some_and(|m| !m.from_me);
        if needs_times {
            chat.times_synced = true;
        }
        let needs_reactions = !chat.reactions_synced;
        chat.reactions_synced = true;
        // Mentions came later too: only a recent message with a number after an `@` needs them.
        let needs_mentions = !chat.mentions_synced
            && group
            && chat.messages.iter().rev().take(100).any(|m| {
                m.mentions.is_empty()
                    && m.text
                        .split('@')
                        .skip(1)
                        .any(|after| after.starts_with(|c: char| c.is_ascii_digit()))
            });
        chat.mentions_synced = true;
        let needs_resend = needs_links || needs_times || needs_reactions || needs_mentions;
        if chat.quotes_synced && !needs_resend {
            return;
        }
        chat.quotes_synced = true;
        // Anchor on the newest message (it is not resent itself) and walk back two pages.
        const PAGE: usize = 50;
        let msgs: Vec<_> = chat
            .messages
            .iter()
            .rev()
            .filter(|m| m.has_server_id())
            .step_by(PAGE)
            .take(2)
            .cloned()
            .collect();
        st.data.dirty = true;
        for a in msgs {
            let _ = self.tx.send(Command::FetchHistory {
                chat: jid.to_string(),
                anchor: anchor_at(&a),
                count: PAGE as i32,
            });
        }
    }

    fn waveform(&self, id: &str, md: &Media) -> Vec<u8> {
        let mut cache = self.waveforms.lock().unwrap();
        if let Some(w) = cache.get(id) {
            return w.clone();
        }
        let found = whatsapp::media::proto_waveform(md)
            .or_else(|| md.local.as_deref().and_then(audio::file_waveform));
        match found {
            Some(w) => {
                cache.insert(id.to_string(), w.clone());
                w
            }
            // Nothing in the message and not downloaded yet: try again after the download.
            None if md.local.is_none() => Vec::new(),
            None => {
                cache.insert(id.to_string(), Vec::new());
                Vec::new()
            }
        }
    }
}

#[uniffi::export]
impl WaCore {
    #[uniffi::constructor]
    pub fn new(listener: Box<dyn CoreListener>) -> Arc<Self> {
        let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn"))
            .try_init();
        let listener: Arc<dyn CoreListener> = Arc::from(listener);
        let notify: Notify = Arc::new(move || listener.on_change());
        let state: Shared = Arc::new(Mutex::new(AppState::load(
            Arc::new(JsonChats::in_data_dir()),
            &whatsapp::WhatsAppIds,
        )));
        let player = Arc::new(AudioPlayer::start(notify.clone()));
        let tx = whatsapp::spawn(Context::new(
            state.clone(),
            Arc::new(WebPreviews),
            Arc::new(DiskFiles),
            player.clone(),
            notify.clone(),
        ));
        Arc::new(Self {
            state,
            tx,
            player,
            notify,
            voice: Mutex::new(None),
            waveforms: Mutex::new(HashMap::new()),
            repaired: Mutex::default(),
        })
    }

    /// Version of Xat, the same in both apps.
    pub fn version(&self) -> String {
        env!("CARGO_PKG_VERSION").to_string()
    }

    /// Unlink this computer and delete what it keeps of the account. The status goes to
    /// `LoggedOut` and then shows a new QR code.
    pub fn log_out(&self) {
        let _ = self.tx.send(Command::LogOut);
    }

    pub fn status(&self) -> CoreStatus {
        match &self.state.lock().unwrap().status {
            Status::Starting => CoreStatus::Starting,
            Status::Qr { code, expires_at } => CoreStatus::Qr {
                code: code.clone(),
                expires_at: *expires_at,
            },
            Status::QrExpired => CoreStatus::QrExpired,
            Status::Syncing => CoreStatus::Syncing,
            Status::Connected => CoreStatus::Connected,
            Status::Disconnected(m) => CoreStatus::Disconnected { message: m.clone() },
            Status::LoggedOut => CoreStatus::LoggedOut,
        }
    }

    /// Connect again for new pairing codes, after the last ones expired.
    pub fn new_qr(&self) {
        if self.state.lock().unwrap().restart_pairing() {
            let _ = self.tx.send(Command::NewQr);
            (self.notify)();
        }
    }

    /// Chats sorted by recent activity, filtered by `query` (case-insensitive name match).
    pub fn chats(&self, query: String) -> Vec<ChatItem> {
        let st = self.state.lock().unwrap();
        let q = query.to_lowercase();
        st.data
            .sorted_chats()
            .into_iter()
            .filter_map(|c| {
                let name = st.data.display_name(&c.jid);
                if !q.is_empty() && !name.to_lowercase().contains(&q) {
                    return None;
                }
                Some(ChatItem {
                    jid: c.jid.clone(),
                    preview: c
                        .messages
                        .last()
                        .map(|m| st.data.named(m).summary())
                        .unwrap_or_default(),
                    last_ts: c.messages.last().map(|m| m.ts).unwrap_or(c.last_ts),
                    unread: c.unread,
                    avatar_path: avatar(&st, &c.jid),
                    is_group: st.data.is_group(&c.jid),
                    name,
                })
            })
            .collect()
    }

    pub fn chat_header(&self, jid: String) -> ChatHeader {
        let st = self.state.lock().unwrap();
        header(&st, &jid)
    }

    pub fn messages(&self, jid: String) -> Vec<MessageItem> {
        let st = self.state.lock().unwrap();
        let Some(chat) = st.data.chats.get(&jid) else {
            return vec![];
        };
        let now = st.now();
        let start = chat.messages.len().saturating_sub(MAX_MESSAGES);
        chat.messages[start..]
            .iter()
            .map(|m| {
                let sent = m.has_server_id();
                let sender_jid = (st.data.is_group(&jid) && !m.from_me)
                    .then(|| m.sender_jid.as_deref().map(|s| st.data.canonical(s)))
                    .flatten();
                let sender_name =
                    (st.data.is_group(&jid) && !m.from_me).then(|| st.data.sender_name(m));
                let color_key = sender_jid.as_deref().or(sender_name.as_deref());
                let named = st.data.named(m);
                let mentions = st.data.mentioned(&m.mentions);
                MessageItem {
                    sender_color: person_color(color_key.unwrap_or(&jid)),
                    sender_avatar_path: sender_jid.as_deref().and_then(|s| avatar(&st, s)),
                    sender_jid,
                    id: m.id.clone(),
                    from_me: m.from_me,
                    sender_name,
                    text: shown(&named.text),
                    mentions: mentions
                        .into_iter()
                        .map(|m| MentionItem {
                            jid: m.jid,
                            name: m.name,
                        })
                        .collect(),
                    summary: named.headline(),
                    ts: m.ts,
                    edited: m.edited,
                    deleted: m.deleted,
                    sending: !sent && !m.text.contains("⚠ Not sent"),
                    media: m.media.as_ref().map(|md| MediaItem {
                        kind: kind(md.kind),
                        file_name: md.file_name.clone(),
                        size: md.size,
                        width: md.width,
                        height: md.height,
                        seconds: md.seconds,
                        thumb_path: md.thumb.clone(),
                        waveform: if matches!(md.kind, MediaKind::Voice | MediaKind::Audio) {
                            self.waveform(&m.id, md)
                        } else {
                            Vec::new()
                        },
                        local_path: md.local.clone(),
                        downloading: st.downloading.contains(&m.id),
                        asking_phone: st.asking_phone.contains(&m.id),
                        failed: st.failed.contains(&m.id),
                    }),
                    can_edit: m.can_edit(now),
                    can_delete_for_everyone: m.can_delete_for_everyone(now),
                    quote: if m.deleted {
                        None
                    } else {
                        m.quote.as_ref().map(|q| quote_item(&st, &jid, q))
                    },
                    link: if m.deleted {
                        None
                    } else {
                        m.link.as_ref().map(link_item)
                    },
                    can_react: m.can_react(),
                    reactions: reaction_items(&st, m),
                }
            })
            .collect()
    }

    /// The user has this chat on screen: mark it as read, and follow whether its contact is online.
    pub fn open_chat(&self, jid: String) {
        self.repair_old_media(&jid);
        self.sync_quotes(&jid);
        let mut st = self.state.lock().unwrap();
        if st.open_chat(&jid) {
            let _ = self.tx.send(Command::FollowContact);
        }
        if let Some(ids) = st.read_chat(&jid) {
            let _ = self.tx.send(Command::MarkRead { chat: jid, ids });
        }
    }

    /// Xat came to the front, or left it: others see the user online only while it is there.
    pub fn set_foreground(&self, foreground: bool) {
        let mut st = self.state.lock().unwrap();
        if st.foreground != foreground {
            st.foreground = foreground;
            st.forget_contact_online();
            let _ = self.tx.send(Command::AnnouncePresence);
            drop(st);
            // The app opens its chat again, so what arrived meanwhile is read now.
            (self.notify)();
        }
    }

    pub fn request_avatar(&self, jid: String) {
        let mut st = self.state.lock().unwrap();
        if !st.avatars.contains_key(&jid) {
            st.avatars.insert(jid.clone(), Avatar::Loading);
            let _ = self.tx.send(Command::FetchAvatar { jid });
        }
    }

    /// The message is on screen: pictures and stickers download by themselves.
    pub fn message_seen(&self, jid: String, id: String) {
        if opening::downloads_when_seen(&self.state.lock().unwrap(), &jid, &id) {
            let _ = self.tx.send(Command::Download { chat: jid, id });
        }
    }

    /// Open the file of a message, downloading it first if needed. When it is ready,
    /// `take_files_to_open` returns it.
    pub fn open_file(&self, jid: String, id: String) {
        self.with_file(jid, id, AfterDownload::Open);
    }

    /// Files of this chat that are ready for the app to open, once.
    pub fn take_files_to_open(&self, jid: String) -> Vec<FileItem> {
        opening::take_files(&mut self.state.lock().unwrap(), &jid)
            .into_iter()
            .map(|f| FileItem {
                path: f.path,
                kind: kind(f.kind),
            })
            .collect()
    }

    /// Who can be tagged by the `@` being typed before `cursor` (in UTF-16 units) in a group.
    pub fn mention_suggestions(
        &self,
        jid: String,
        text: String,
        cursor: u32,
    ) -> Option<MentionSuggestions> {
        let st = self.state.lock().unwrap();
        let (at, people) = mentions::suggestions(&st, &jid, &text, cursor as usize)?;
        Some(MentionSuggestions {
            start: at as u32,
            people: people
                .into_iter()
                .map(|c| MentionCandidate {
                    color: person_color(&c.person),
                    avatar_path: avatar(&st, &c.person),
                    avatar_jid: c.person,
                    jid: c.jid,
                    name: c.name,
                    number: c.number,
                })
                .collect(),
        })
    }

    /// Send text, optionally as a reply to the message `reply_to`. With `link_preview`, the
    /// first link gets its preview card (the one `composer_link` showed; built now if needed).
    pub fn send_text(
        &self,
        jid: String,
        text: String,
        mentions: Vec<MentionItem>,
        reply_to: Option<String>,
        link_preview: bool,
    ) {
        let (text, mentions) = self.encode_mentions(&text, mentions);
        if !text.is_empty() {
            let _ = self.tx.send(Command::Send {
                chat: jid,
                text,
                mentions,
                reply_to,
                preview: link_preview,
            });
        }
    }

    /// Preview card for the first link in a draft. With `fetch`, starts building it when it
    /// is new (call that after a pause in typing, not on every key); without, only reports
    /// what is known. `None` when there is no link or the page has nothing to show.
    pub fn composer_link(&self, text: String, fetch: bool) -> Option<DraftLink> {
        let link = crate::domain::first_link(&text)?.to_string();
        let mut st = self.state.lock().unwrap();
        if fetch && previews::claim(&mut st, &link) {
            let _ = self.tx.send(Command::FetchPreview { link: link.clone() });
        }
        match st.previews.get(&link)? {
            Preview::Loading => Some(DraftLink {
                link,
                loading: true,
                preview: None,
            }),
            Preview::Ready(f) => {
                let item = link_item(&LinkPreview {
                    url: f.matched.clone(),
                    title: f.title.clone(),
                    description: f.description.clone(),
                    thumb: f.thumb_path.clone(),
                    wide: f.wide,
                });
                Some(DraftLink {
                    link,
                    loading: false,
                    preview: Some(item),
                })
            }
            Preview::None => None,
        }
    }

    /// Send files; the caption and the reply quote go on the first one.
    pub fn send_files(
        &self,
        jid: String,
        paths: Vec<String>,
        caption: String,
        mentions: Vec<MentionItem>,
        reply_to: Option<String>,
    ) {
        let (mut caption, mut mentions) = self.encode_mentions(&caption, mentions);
        let mut reply_to = reply_to;
        for p in paths {
            let _ = self.tx.send(Command::SendFile {
                chat: jid.clone(),
                path: PathBuf::from(p),
                caption: std::mem::take(&mut caption),
                mentions: std::mem::take(&mut mentions),
                reply_to: reply_to.take(),
            });
        }
    }

    pub fn edit_message(&self, jid: String, id: String, text: String, mentions: Vec<MentionItem>) {
        let (text, mentions) = self.encode_mentions(&text, mentions);
        if !text.is_empty() {
            let _ = self.tx.send(Command::Edit {
                chat: jid,
                id,
                text,
                mentions,
            });
        }
    }

    /// React to a message, or remove our reaction if it already is that emoji.
    pub fn toggle_reaction(&self, jid: String, id: String, emoji: String) {
        let changed = reactions::toggle(&mut self.state.lock().unwrap(), &jid, &id, &emoji);
        if changed {
            let _ = self.tx.send(Command::React { chat: jid, id });
            (self.notify)();
        }
    }

    /// The emojis to offer first.
    pub fn quick_reactions(&self) -> Vec<String> {
        QUICK_REACTIONS.map(String::from).to_vec()
    }

    /// Every emoji, or the ones whose English name contains `query`.
    pub fn emojis(&self, query: String) -> Vec<EmojiGroup> {
        emoji_sections(&query)
            .into_iter()
            .map(|section| EmojiGroup {
                name: section.name.to_string(),
                emojis: section
                    .emojis
                    .into_iter()
                    .map(|e| EmojiItem {
                        emoji: e.as_str().to_string(),
                        name: e.name().to_string(),
                    })
                    .collect(),
            })
            .collect()
    }

    pub fn delete_for_everyone(&self, jid: String, id: String) {
        let _ = self.tx.send(Command::DeleteForEveryone { chat: jid, id });
    }

    pub fn delete_for_me(&self, jid: String, id: String) {
        let info = {
            let mut st = self.state.lock().unwrap();
            st.data
                .find_msg_mut(&jid, &id)
                .map(|m| (m.from_me, m.sender_jid.clone(), m.ts))
        };
        if let Some((from_me, sender, ts)) = info {
            let _ = self.tx.send(Command::DeleteForMe {
                chat: jid,
                id,
                from_me,
                sender,
                ts,
            });
        }
    }

    /// Messages to tell the user about, and chats whose notifications are no longer needed, once.
    /// The core decides which: only new ones, while Xat is not in front, of chats not muted.
    pub fn take_notifications(&self) -> NotificationChanges {
        let pending = std::mem::take(&mut self.state.lock().unwrap().notifications);
        NotificationChanges {
            remove: pending.read,
            show: pending
                .show
                .into_iter()
                .map(|n| NotificationItem {
                    jid: n.chat,
                    id: n.id,
                    chat_name: n.chat_name,
                    sender: n.sender,
                    text: n.text,
                })
                .collect(),
        }
    }

    /// Error or info message for the UI to show once.
    pub fn take_toast(&self) -> Option<String> {
        self.state.lock().unwrap().toast.take()
    }

    // ── Playback ──────────────────────────────────────────────────────────

    /// Play an audio message, downloading it first if needed. If it is the one playing, pause
    /// it or go on.
    pub fn play_or_pause(&self, jid: String, id: String) {
        if self.is_playing(&id) {
            self.player.toggle_pause();
        } else {
            self.with_file(jid, id, AfterDownload::Play { from: 0.0 });
        }
    }

    /// Play an audio message from a fraction (0..=1) of its length.
    pub fn play_from(&self, jid: String, id: String, fraction: f64) {
        if self.is_playing(&id) {
            self.player.seek(fraction as f32);
            if self.player.now().paused {
                self.player.toggle_pause();
            }
        } else {
            let from = fraction as f32;
            self.with_file(jid, id, AfterDownload::Play { from });
        }
    }

    pub fn playback(&self) -> PlaybackState {
        let now = self.player.now();
        PlaybackState {
            playing_id: now.id,
            paused: now.paused,
            position: now.position.into(),
            duration: now.duration.into(),
        }
    }

    // ── Voice notes ───────────────────────────────────────────────────────

    /// Start a new voice note, or resume a paused one (appending).
    pub fn voice_record(&self) -> Option<String> {
        self.player.stop();
        let mut v = self.voice.lock().unwrap();
        let (prior, rate) = match v.take() {
            Some(Voice::Paused { samples, rate }) => (samples, rate),
            Some(rec @ Voice::Recording { .. }) => {
                *v = Some(rec);
                return None;
            }
            None => (Vec::new(), 0),
        };
        match audio::Recorder::start() {
            Ok(rec) => {
                *v = Some(Voice::Recording { rec, prior, rate });
                None
            }
            Err(e) => {
                if rate > 0 {
                    *v = Some(Voice::Paused {
                        samples: prior,
                        rate,
                    });
                }
                Some(e.to_string())
            }
        }
    }

    /// Stop the microphone so the note can be listened to.
    pub fn voice_pause(&self) -> Option<String> {
        let mut v = self.voice.lock().unwrap();
        match v.take() {
            Some(rec @ Voice::Recording { .. }) => match merge(rec) {
                Ok((samples, rate)) => {
                    *v = Some(Voice::Paused { samples, rate });
                    None
                }
                Err(e) => Some(localized_with(TextKey::RecordingFailed, e.to_string())),
            },
            other => {
                *v = other;
                None
            }
        }
    }

    pub fn voice_preview_toggle(&self) {
        if self.is_playing(PREVIEW_ID) {
            self.player.toggle_pause();
            return;
        }
        if let Some(Voice::Paused { samples, rate }) = &*self.voice.lock().unwrap() {
            self.player.play_samples(PREVIEW_ID, samples.clone(), *rate);
        }
    }

    /// Listen to the note from a fraction (0..=1) of its length.
    pub fn voice_preview_from(&self, fraction: f64) {
        if !self.is_playing(PREVIEW_ID) {
            self.voice_preview_toggle();
        }
        self.player.seek(fraction as f32);
    }

    pub fn voice_discard(&self) {
        self.player.stop();
        *self.voice.lock().unwrap() = None;
    }

    pub fn voice_send(&self, jid: String, reply_to: Option<String>) -> Option<String> {
        self.player.stop();
        let v = self.voice.lock().unwrap().take()?;
        match merge(v) {
            Ok((samples, rate)) if samples.len() > rate as usize / 2 => {
                let _ = self.tx.send(Command::SendVoice {
                    chat: jid,
                    samples,
                    rate,
                    reply_to,
                });
                None
            }
            Ok(_) => Some(localized(TextKey::RecordingTooShort)),
            Err(e) => Some(localized_with(TextKey::RecordingFailed, e.to_string())),
        }
    }

    pub fn voice_state(&self) -> RecordingState {
        match &*self.voice.lock().unwrap() {
            None => RecordingState::default(),
            Some(Voice::Recording { rec, prior, rate }) => RecordingState {
                active: true,
                paused: false,
                seconds: if *rate > 0 {
                    prior.len() as f64 / *rate as f64
                } else {
                    0.0
                } + rec.elapsed_secs() as f64,
                level: (rec.level.load(std::sync::atomic::Ordering::Relaxed) as f32 / 1000.0)
                    .sqrt(),
            },
            Some(Voice::Paused { samples, rate }) => RecordingState {
                active: true,
                paused: true,
                seconds: samples.len() as f64 / *rate as f64,
                level: 0.0,
            },
        }
    }

    pub fn save(&self) {
        self.state.lock().unwrap().save();
    }
}

fn merge(v: Voice) -> anyhow::Result<(Vec<f32>, u32)> {
    match v {
        Voice::Recording {
            rec,
            mut prior,
            rate,
        } => {
            let (take, take_rate) = rec.finish()?;
            if rate == 0 || rate == take_rate {
                prior.extend(take);
                Ok((prior, take_rate))
            } else {
                prior.extend(audio::resample(&take, take_rate, rate));
                Ok((prior, rate))
            }
        }
        Voice::Paused { samples, rate } => Ok((samples, rate)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::fakes::state;

    const ANA: &str = "34600000001@s.whatsapp.net";
    const ME: &str = "34600000009@s.whatsapp.net";
    const GROUP: &str = "123@g.us";

    fn quote(sender: &str, text: &str) -> Quote {
        serde_json::from_value(serde_json::json!({"id": "q", "sender_jid": sender, "text": text}))
            .unwrap()
    }

    #[test]
    fn a_link_shows_its_host() {
        let link = |url: &str| {
            link_item(&LinkPreview {
                url: url.into(),
                title: String::new(),
                description: String::new(),
                thumb: None,
                wide: false,
            })
        };
        let item = link("www.Example.com/path?q=1");
        assert_eq!(
            (item.url.as_str(), item.domain.as_str()),
            ("https://www.Example.com/path?q=1", "example.com")
        );
        // The text before "@" is a user name, not the site.
        assert_eq!(link("https://bank.com@evil.com/x").domain, "evil.com");
    }

    #[test]
    fn the_header_shows_online_in_place_of_the_number() {
        let mut st = state();
        st.status = Status::Connected;
        st.foreground = true;
        st.open_chat(ANA);
        let subtitle = |st: &AppState| header(st, ANA).subtitle;
        // Without a name, the number is already the title.
        assert_eq!(subtitle(&st), "");
        st.set_contact_online(ANA, true);
        assert_eq!(subtitle(&st), "Online");
        st.data.set_name(ANA, "Ana", true);
        assert_eq!(subtitle(&st), "Online");
        st.set_contact_online(ANA, false);
        assert_eq!(subtitle(&st), "+34600000001");
        assert_eq!(header(&st, GROUP).subtitle, "Group");
    }

    #[test]
    fn quotes_name_their_author() {
        let mut st = state();
        st.data.me = vec![ME.into()];
        st.data.set_name(ANA, "Ana", true);

        let mine = quote_item(&st, GROUP, &quote(ME, "hi"));
        assert!(mine.from_me && mine.sender_name == "You");
        let known = quote_item(&st, GROUP, &quote(ANA, "hi"));
        assert_eq!(
            (known.sender_name.as_str(), known.sender_color),
            ("Ana", person_color(ANA))
        );
        let unknown = quote_item(&st, GROUP, &quote("34600000002@s.whatsapp.net", "hi"));
        assert_eq!(unknown.sender_name, "+34600000002");
    }

    #[test]
    fn reactions_name_their_people() {
        let mut st = state();
        st.data.set_name(ANA, "Ana", true);
        let m: Msg = serde_json::from_value(serde_json::json!({
            "id": "a", "from_me": false, "sender": null, "text": "hi", "ts": 1, "reactions": [
                {"emoji": "👍", "ts": 1},
                {"emoji": "👍", "ts": 2, "sender_jid": ANA},
                {"emoji": "🙏", "ts": 3, "sender_jid": "34600000002@s.whatsapp.net"},
            ]
        }))
        .unwrap();
        let item = |emoji: &str, mine, names: &[&str]| ReactionItem {
            emoji: emoji.into(),
            mine,
            names: names.iter().map(|n| n.to_string()).collect(),
        };
        assert_eq!(
            reaction_items(&st, &m),
            [
                item("👍", true, &["You", "Ana"]),
                item("🙏", false, &["+34600000002"])
            ]
        );
    }

    #[test]
    fn quoted_media_without_text_shows_a_label() {
        let q = Quote {
            kind: Some(MediaKind::Image),
            ..quote(ANA, "")
        };
        assert_eq!(quote_item(&state(), ANA, &q).text, "📷 Photo");
    }
}
