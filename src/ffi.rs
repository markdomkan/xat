//! Swift-facing API (UniFFI). The UI pulls snapshots (`chats`, `messages`, …)
//! and the core calls `CoreListener::on_change` whenever something changed.

use crate::backend::{self, Command, Shared};
use crate::preview::Preview;
use crate::store::{
    AppState, Avatar, MediaKind, Status, is_group, is_media_placeholder, pretty_jid,
};
use crate::{audio, media};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc as std_mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc::UnboundedSender;

const EDIT_WINDOW: i64 = 15 * 60;
const REVOKE_WINDOW: i64 = 60 * 60 * 60;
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
    Qr { code: String },
    Syncing,
    Connected,
    Disconnected { message: String },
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

#[derive(uniffi::Record, Clone)]
pub struct MessageItem {
    pub id: String,
    pub from_me: bool,
    pub sender_name: Option<String>,
    /// Canonical jid of the sender in group chats (phone-number form when known).
    pub sender_jid: Option<String>,
    pub sender_avatar_path: Option<String>,
    pub text: String,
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

fn link_item(l: &crate::store::LinkPreview) -> LinkItem {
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
    /// Key for the sender colour (canonical jid when known).
    pub sender_key: String,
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

enum AudioCmd {
    File(String, String),
    Samples(String, Vec<f32>, u32),
    Toggle,
    Stop,
    Seek(f32),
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
    audio_tx: Mutex<std_mpsc::Sender<AudioCmd>>,
    playback: Arc<Mutex<PlaybackState>>,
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

fn avatar(st: &AppState, jid: &str) -> Option<String> {
    match st.avatars.get(jid) {
        Some(Avatar::Path(p)) => Some(p.clone()),
        _ => None,
    }
}

fn media_label(kind: MediaKind, seconds: u32, file_name: Option<&str>) -> String {
    match kind {
        MediaKind::Image => "📷 Photo".to_string(),
        MediaKind::Video => "🎥 Video".into(),
        MediaKind::Gif => "GIF".into(),
        MediaKind::Audio => "🎵 Audio".into(),
        MediaKind::Voice => format!("🎤 Voice message ({}:{:02})", seconds / 60, seconds % 60),
        MediaKind::Document => format!("📄 {}", file_name.unwrap_or("Document")),
        MediaKind::Sticker => "Sticker".into(),
    }
}

/// Who wrote a quoted message and what to show for it.
fn quote_item(st: &AppState, chat_jid: &str, q: &crate::store::Quote) -> QuoteItem {
    let original = st
        .data
        .chats
        .get(chat_jid)
        .and_then(|c| c.messages.iter().rev().find(|m| m.id == q.id));
    let sender = q.sender_jid.as_deref().map(|s| st.canonical(s));
    let is_me = |j: &str| st.data.me.iter().any(|m| m == j || st.canonical(m) == j);
    let from_me = match (original, &sender) {
        (Some(o), _) => o.from_me,
        (None, Some(s)) => is_me(s) || q.sender_jid.as_deref().is_some_and(is_me),
        (None, None) => false,
    };
    let (sender_name, sender_key) = if from_me {
        ("You".to_string(), "me".to_string())
    } else if is_group(chat_jid) {
        let key = sender
            .clone()
            .or_else(|| original.and_then(|o| o.sender_jid.as_deref().map(|s| st.canonical(s))));
        let name = key
            .as_ref()
            .and_then(|k| st.data.names.get(k).cloned())
            .or_else(|| original.and_then(|o| o.sender.clone()))
            .or_else(|| key.as_deref().map(pretty_jid))
            .unwrap_or_default();
        (name.clone(), key.unwrap_or(name))
    } else {
        (st.display_name(chat_jid), chat_jid.to_string())
    };
    let label = q
        .kind
        .map(|k| media_label(k, q.seconds, q.file_name.as_deref()));
    let text = if q.text.is_empty() {
        label.unwrap_or_default()
    } else {
        q.text.clone()
    };
    QuoteItem {
        id: q.id.clone(),
        from_me,
        sender_name,
        sender_key,
        text,
        media: q.kind.map(kind),
        thumb_path: q.thumb.clone(),
    }
}

fn preview(m: &crate::store::Msg) -> String {
    if m.deleted {
        return "🚫 Message deleted".into();
    }
    let body = match &m.media {
        Some(media) => {
            let label = media_label(media.kind, media.seconds, media.file_name.as_deref());
            if m.text.is_empty() {
                label
            } else {
                m.text.clone()
            }
        }
        None => m.text.lines().next().unwrap_or("").to_string(),
    };
    if m.from_me {
        format!("You: {body}")
    } else {
        body
    }
}

/// Owns the audio output on its own thread and publishes playback progress.
fn spawn_audio(
    playback: Arc<Mutex<PlaybackState>>,
    notify: backend::Notify,
) -> std_mpsc::Sender<AudioCmd> {
    let (tx, rx) = std_mpsc::channel::<AudioCmd>();
    std::thread::Builder::new()
        .name("audio".into())
        .spawn(move || {
            let mut player = audio::Player::default();
            let mut was_playing = false;
            loop {
                match rx.recv_timeout(Duration::from_millis(100)) {
                    Ok(AudioCmd::File(id, path)) => {
                        if let Err(e) = player.play(&id, &path) {
                            log::warn!("play failed: {e}");
                        }
                    }
                    Ok(AudioCmd::Samples(id, s, rate)) => {
                        if let Err(e) = player.play_samples(&id, &s, rate) {
                            log::warn!("preview failed: {e}");
                        }
                    }
                    Ok(AudioCmd::Toggle) => player.toggle_pause(),
                    Ok(AudioCmd::Stop) => player.stop(),
                    Ok(AudioCmd::Seek(f)) => player.seek(f),
                    Err(std_mpsc::RecvTimeoutError::Timeout) => {}
                    Err(std_mpsc::RecvTimeoutError::Disconnected) => return,
                }
                let _ = player.progress(); // clears state when finished
                let playing = player.playing.is_some();
                *playback.lock().unwrap() = PlaybackState {
                    playing_id: player.playing.clone(),
                    paused: player.is_paused(),
                    position: player.position() as f64,
                    duration: player.duration as f64,
                };
                if playing || was_playing {
                    notify();
                }
                was_playing = playing;
            }
        })
        .expect("audio thread");
    tx
}

impl WaCore {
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
                m.media.is_none() && !m.id.starts_with("local-") && is_media_placeholder(&m.text)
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
                anchor_id: a.id.clone(),
                anchor_from_me: a.from_me,
                anchor_ts: a.ts,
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

    /// Messages saved before replies and link previews were supported have neither. Ask the
    /// phone once per chat to resend the recent history; the copies fill them in (see `push_message`).
    fn sync_quotes(&self, jid: &str) {
        let mut st = self.state.lock().unwrap();
        if !matches!(st.status, Status::Connected) {
            return;
        }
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
        if chat.quotes_synced && !needs_links {
            return;
        }
        chat.quotes_synced = true;
        // Anchor on the newest message (it is not resent itself) and walk back two pages.
        const PAGE: usize = 50;
        let msgs: Vec<_> = chat
            .messages
            .iter()
            .rev()
            .filter(|m| !m.id.starts_with("local-"))
            .step_by(PAGE)
            .take(2)
            .cloned()
            .collect();
        st.dirty = true;
        for a in msgs {
            let _ = self.tx.send(Command::FetchHistory {
                chat: jid.to_string(),
                anchor_id: a.id,
                anchor_from_me: a.from_me,
                anchor_ts: a.ts,
                count: PAGE as i32,
            });
        }
    }

    fn waveform(&self, id: &str, md: &crate::store::Media) -> Vec<u8> {
        let mut cache = self.waveforms.lock().unwrap();
        if let Some(w) = cache.get(id) {
            return w.clone();
        }
        let found = media::proto_waveform(md)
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
        let notify: backend::Notify = Arc::new(move || listener.on_change());
        let state: Shared = Arc::new(Mutex::new(AppState::load()));
        let tx = backend::spawn(state.clone(), notify.clone());
        let playback = Arc::new(Mutex::new(PlaybackState::default()));
        let audio_tx = spawn_audio(playback.clone(), notify);
        Arc::new(Self {
            state,
            tx,
            audio_tx: Mutex::new(audio_tx),
            playback,
            voice: Mutex::new(None),
            waveforms: Mutex::new(HashMap::new()),
            repaired: Mutex::default(),
        })
    }

    pub fn status(&self) -> CoreStatus {
        match &self.state.lock().unwrap().status {
            Status::Starting => CoreStatus::Starting,
            Status::Qr(code) => CoreStatus::Qr { code: code.clone() },
            Status::Syncing => CoreStatus::Syncing,
            Status::Connected => CoreStatus::Connected,
            Status::Disconnected(m) => CoreStatus::Disconnected { message: m.clone() },
            Status::LoggedOut => CoreStatus::LoggedOut,
        }
    }

    /// Chats sorted by recent activity, filtered by `query` (case-insensitive name match).
    pub fn chats(&self, query: String) -> Vec<ChatItem> {
        let st = self.state.lock().unwrap();
        let q = query.to_lowercase();
        st.sorted_chats()
            .into_iter()
            .filter_map(|c| {
                let name = st.display_name(&c.jid);
                if !q.is_empty() && !name.to_lowercase().contains(&q) {
                    return None;
                }
                Some(ChatItem {
                    jid: c.jid.clone(),
                    preview: c.messages.last().map(preview).unwrap_or_default(),
                    last_ts: c.messages.last().map(|m| m.ts).unwrap_or(c.last_ts),
                    unread: c.unread,
                    avatar_path: avatar(&st, &c.jid),
                    is_group: is_group(&c.jid),
                    name,
                })
            })
            .collect()
    }

    pub fn chat_header(&self, jid: String) -> ChatHeader {
        let st = self.state.lock().unwrap();
        let name = st.display_name(&jid);
        let group = is_group(&jid);
        let subtitle = if group {
            "Group".to_string()
        } else {
            pretty_jid(&jid)
        };
        ChatHeader {
            subtitle: if subtitle == name {
                String::new()
            } else {
                subtitle
            },
            avatar_path: avatar(&st, &jid),
            is_group: group,
            name,
        }
    }

    pub fn messages(&self, jid: String) -> Vec<MessageItem> {
        let st = self.state.lock().unwrap();
        let Some(chat) = st.data.chats.get(&jid) else {
            return vec![];
        };
        let now = chrono::Utc::now().timestamp();
        let start = chat.messages.len().saturating_sub(MAX_MESSAGES);
        chat.messages[start..]
            .iter()
            .map(|m| {
                let sent = !m.id.starts_with("local-");
                let age = now - m.ts;
                let sender_jid = (is_group(&jid) && !m.from_me)
                    .then(|| m.sender_jid.as_deref().map(|s| st.canonical(s)))
                    .flatten();
                MessageItem {
                    sender_avatar_path: sender_jid.as_deref().and_then(|s| avatar(&st, s)),
                    sender_jid,
                    id: m.id.clone(),
                    from_me: m.from_me,
                    sender_name: (is_group(&jid) && !m.from_me).then(|| {
                        m.sender_jid
                            .as_ref()
                            .and_then(|s| st.data.names.get(&st.canonical(s)).cloned())
                            .or_else(|| m.sender.clone())
                            .or_else(|| m.sender_jid.as_deref().map(pretty_jid))
                            .unwrap_or_default()
                    }),
                    text: m.text.clone(),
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
                    can_edit: m.from_me
                        && sent
                        && !m.deleted
                        && m.media.is_none()
                        && age < EDIT_WINDOW,
                    can_delete_for_everyone: m.from_me && sent && !m.deleted && age < REVOKE_WINDOW,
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
                }
            })
            .collect()
    }

    /// Mark the chat as read.
    pub fn open_chat(&self, jid: String) {
        self.repair_old_media(&jid);
        self.sync_quotes(&jid);
        let mut st = self.state.lock().unwrap();
        if let Some(chat) = st.data.chats.get_mut(&jid)
            && chat.unread > 0
        {
            let ids = chat
                .messages
                .iter()
                .rev()
                .filter(|m| !m.from_me && !m.id.starts_with("local-"))
                .take(chat.unread as usize)
                .map(|m| (m.id.clone(), m.sender_jid.clone()))
                .collect();
            chat.unread = 0;
            st.dirty = true;
            let _ = self.tx.send(Command::MarkRead { chat: jid, ids });
        }
    }

    pub fn request_avatar(&self, jid: String) {
        let mut st = self.state.lock().unwrap();
        if !st.avatars.contains_key(&jid) {
            st.avatars.insert(jid.clone(), Avatar::Loading);
            let _ = self.tx.send(Command::FetchAvatar { jid });
        }
    }

    pub fn download(&self, jid: String, id: String) {
        self.state.lock().unwrap().failed.remove(&id);
        let _ = self.tx.send(Command::Download { chat: jid, id });
    }

    /// Send text, optionally as a reply to the message `reply_to`. With `link_preview`, the
    /// first link gets its preview card (the one `composer_link` showed; built now if needed).
    pub fn send_text(
        &self,
        jid: String,
        text: String,
        reply_to: Option<String>,
        link_preview: bool,
    ) {
        let text = text.trim().to_string();
        if !text.is_empty() {
            let _ = self.tx.send(Command::Send {
                chat: jid,
                text,
                reply_to,
                preview: link_preview,
            });
        }
    }

    /// Preview card for the first link in a draft. With `fetch`, starts building it when it
    /// is new (call that after a pause in typing, not on every key); without, only reports
    /// what is known. `None` when there is no link or the page has nothing to show.
    pub fn composer_link(&self, text: String, fetch: bool) -> Option<DraftLink> {
        let link = crate::preview::first_link(&text)?.to_string();
        let mut st = self.state.lock().unwrap();
        if fetch && crate::backend::claim_preview(&mut st, &link) {
            let _ = self.tx.send(Command::FetchPreview { link: link.clone() });
        }
        match st.previews.get(&link)? {
            Preview::Loading => Some(DraftLink {
                link,
                loading: true,
                preview: None,
            }),
            Preview::Ready(f) => {
                let item = link_item(&crate::store::LinkPreview {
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
        reply_to: Option<String>,
    ) {
        let mut caption = caption.trim().to_string();
        let mut reply_to = reply_to;
        for p in paths {
            let _ = self.tx.send(Command::SendFile {
                chat: jid.clone(),
                path: PathBuf::from(p),
                caption: std::mem::take(&mut caption),
                reply_to: reply_to.take(),
            });
        }
    }

    pub fn edit_message(&self, jid: String, id: String, text: String) {
        let text = text.trim().to_string();
        if !text.is_empty() {
            let _ = self.tx.send(Command::Edit {
                chat: jid,
                id,
                text,
            });
        }
    }

    pub fn delete_for_everyone(&self, jid: String, id: String) {
        let _ = self.tx.send(Command::DeleteForEveryone { chat: jid, id });
    }

    pub fn delete_for_me(&self, jid: String, id: String) {
        let info = {
            let mut st = self.state.lock().unwrap();
            st.find_msg_mut(&jid, &id)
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

    /// Error or info message for the UI to show once.
    pub fn take_toast(&self) -> Option<String> {
        self.state.lock().unwrap().toast.take()
    }

    // ── Playback ──────────────────────────────────────────────────────────

    /// Play a downloaded audio/voice message (call `download` first if needed).
    pub fn play(&self, id: String, path: String) {
        let _ = self.audio_tx.lock().unwrap().send(AudioCmd::File(id, path));
    }

    pub fn toggle_pause(&self) {
        let _ = self.audio_tx.lock().unwrap().send(AudioCmd::Toggle);
    }

    /// Seek the message that is playing to a fraction (0..=1) of its length.
    pub fn seek(&self, fraction: f64) {
        let _ = self
            .audio_tx
            .lock()
            .unwrap()
            .send(AudioCmd::Seek(fraction as f32));
    }

    pub fn stop_playback(&self) {
        let _ = self.audio_tx.lock().unwrap().send(AudioCmd::Stop);
    }

    pub fn playback(&self) -> PlaybackState {
        self.playback.lock().unwrap().clone()
    }

    // ── Voice notes ───────────────────────────────────────────────────────

    /// Start a new voice note, or resume a paused one (appending).
    pub fn voice_record(&self) -> Option<String> {
        self.stop_playback();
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
                Err(e) => Some(format!("Recording failed: {e}")),
            },
            other => {
                *v = other;
                None
            }
        }
    }

    pub fn voice_preview_toggle(&self) {
        let pb = self.playback();
        if pb.playing_id.as_deref() == Some(PREVIEW_ID) {
            self.toggle_pause();
            return;
        }
        if let Some(Voice::Paused { samples, rate }) = &*self.voice.lock().unwrap() {
            let _ = self.audio_tx.lock().unwrap().send(AudioCmd::Samples(
                PREVIEW_ID.into(),
                samples.clone(),
                *rate,
            ));
        }
    }

    pub fn voice_discard(&self) {
        self.stop_playback();
        *self.voice.lock().unwrap() = None;
    }

    pub fn voice_send(&self, jid: String, reply_to: Option<String>) -> Option<String> {
        self.stop_playback();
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
            Ok(_) => Some("Recording too short".into()),
            Err(e) => Some(format!("Recording failed: {e}")),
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
    use crate::store::{LinkPreview, Msg, Quote};

    const ANA: &str = "34600000001@s.whatsapp.net";
    const ME: &str = "34600000009@s.whatsapp.net";
    const GROUP: &str = "123@g.us";

    fn msg(json: serde_json::Value) -> Msg {
        let mut m =
            serde_json::json!({"id": "a", "from_me": false, "sender": null, "text": "", "ts": 1});
        m.as_object_mut()
            .unwrap()
            .extend(json.as_object().unwrap().clone());
        serde_json::from_value(m).unwrap()
    }

    fn quote(sender: &str, text: &str) -> Quote {
        serde_json::from_value(serde_json::json!({"id": "q", "sender_jid": sender, "text": text}))
            .unwrap()
    }

    #[test]
    fn the_chat_list_summarises_the_last_message() {
        let voice = serde_json::json!({"kind": "Voice", "mime": "audio/ogg", "seconds": 65});
        assert_eq!(
            preview(&msg(serde_json::json!({"text": "one\ntwo"}))),
            "one"
        );
        assert_eq!(
            preview(&msg(serde_json::json!({"text": "hi", "from_me": true}))),
            "You: hi"
        );
        assert_eq!(
            preview(&msg(serde_json::json!({"media": voice}))),
            "🎤 Voice message (1:05)"
        );
        assert_eq!(
            preview(&msg(serde_json::json!({"deleted": true}))),
            "🚫 Message deleted"
        );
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
    fn quotes_name_their_author() {
        let mut st = AppState::default();
        st.data.me = vec![ME.into()];
        st.set_name(ANA, "Ana", true);

        let mine = quote_item(&st, GROUP, &quote(ME, "hi"));
        assert!(mine.from_me && mine.sender_name == "You");
        let known = quote_item(&st, GROUP, &quote(ANA, "hi"));
        assert_eq!(
            (known.sender_name.as_str(), known.sender_key.as_str()),
            ("Ana", ANA)
        );
        let unknown = quote_item(&st, GROUP, &quote("34600000002@s.whatsapp.net", "hi"));
        assert_eq!(unknown.sender_name, "+34600000002");
    }

    #[test]
    fn quoted_media_without_text_shows_a_label() {
        let q = Quote {
            kind: Some(MediaKind::Image),
            ..quote(ANA, "")
        };
        assert_eq!(quote_item(&AppState::default(), ANA, &q).text, "📷 Photo");
    }
}
