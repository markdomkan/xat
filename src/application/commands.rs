//! What the user can ask for. Each command runs on its own and leaves its result in the state.

use super::ports::{Channel, HistoryAnchor, LinkPreviews, MediaFiles, Player, Transcriber};
use super::{AppState, media, messages, presence, previews, reactions, reads, transcription};
use crate::domain::UnsentRead;
use crate::texts::{TextKey, localized_with};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::sync::Semaphore;

pub type Shared = Arc<Mutex<AppState>>;
/// Called whenever the state changed and the UI should redraw.
pub type Notify = Arc<dyn Fn() + Send + Sync>;

pub enum Command {
    /// `reply_to` is the id of the message being answered, if any; `preview` attaches the
    /// preview card of the first link in the text.
    Send {
        chat: String,
        text: String,
        mentions: Vec<String>,
        reply_to: Option<String>,
        preview: bool,
    },
    /// Build the preview of a link typed in the composer (already marked as loading).
    FetchPreview {
        link: String,
    },
    SendFile {
        chat: String,
        path: PathBuf,
        caption: String,
        mentions: Vec<String>,
        reply_to: Option<String>,
    },
    SendVoice {
        chat: String,
        samples: Vec<f32>,
        rate: u32,
        reply_to: Option<String>,
    },
    Download {
        chat: String,
        id: String,
    },
    /// Write down what an audio says (already marked in the state).
    Transcribe {
        chat: String,
        id: String,
    },
    FetchAvatar {
        jid: String,
    },
    Edit {
        chat: String,
        id: String,
        text: String,
        mentions: Vec<String>,
    },
    /// Send our current reaction to a message (see `reactions::toggle`).
    React {
        chat: String,
        id: String,
    },
    DeleteForEveryone {
        chat: String,
        id: String,
    },
    DeleteForMe {
        chat: String,
        id: String,
        from_me: bool,
        sender: Option<String>,
        ts: i64,
    },
    /// Ask the phone to resend `count` messages older than the anchor message.
    FetchHistory {
        chat: String,
        anchor: HistoryAnchor,
        count: i32,
    },
    /// (message id, sender jid for group messages)
    MarkRead {
        chat: String,
        ids: Vec<(String, Option<String>)>,
    },
    /// The pairing codes expired and the user wants new ones (already in the state).
    NewQr,
    /// Xat came to the front or left it (already in the state).
    AnnouncePresence,
    /// Another chat was opened (already in the state): know when its contact is online.
    FollowContact,
    /// Unlink this computer from the account.
    LogOut,
}

/// What every command works with.
#[derive(Clone)]
pub struct Context {
    pub state: Shared,
    pub links: Arc<dyn LinkPreviews>,
    pub files: Arc<dyn MediaFiles>,
    pub player: Arc<dyn Player>,
    /// `None` if this computer cannot do it.
    pub transcriber: Option<Arc<dyn Transcriber>>,
    pub repaint: Notify,
    // Limits so scrolling a long chat list doesn't fire hundreds of requests at once.
    pub pictures: Arc<Semaphore>,
    pub downloads: Arc<Semaphore>,
    /// Who we asked WhatsApp to tell us about. Whoever tells WhatsApp something about presence
    /// holds it, so an old announcement never arrives after a newer one.
    pub following: Arc<tokio::sync::Mutex<Option<String>>>,
    /// Reactions go out one by one, so the last choice is also the last to arrive.
    pub reactions: Arc<Semaphore>,
}

impl Context {
    pub fn new(
        state: Shared,
        links: Arc<dyn LinkPreviews>,
        files: Arc<dyn MediaFiles>,
        player: Arc<dyn Player>,
        transcriber: Option<Arc<dyn Transcriber>>,
        repaint: Notify,
    ) -> Self {
        Self {
            state,
            links,
            files,
            player,
            transcriber,
            repaint,
            pictures: Arc::new(Semaphore::new(4)),
            downloads: Arc::new(Semaphore::new(3)),
            following: Arc::default(),
            reactions: Arc::new(Semaphore::new(1)),
        }
    }

    /// Whether the muted chats have already arrived once: from then on, only the changes do.
    pub fn has_all_mutes(&self) -> bool {
        self.state.lock().unwrap().data.mutes_synced
    }

    pub fn toast(&self, text: impl Into<String>) {
        self.state.lock().unwrap().toast = Some(text.into());
    }
}

/// What the channel cannot do is ignored: the apps do not offer it.
pub async fn run(cx: &Context, channel: &dyn Channel, command: Command) {
    let _ = try_run(cx, channel, command).await;
    (cx.repaint)();
}

/// `None` if the channel lacks what the command needs.
async fn try_run(cx: &Context, channel: &dyn Channel, command: Command) -> Option<()> {
    match command {
        Command::Send {
            chat,
            text,
            mentions,
            reply_to,
            preview,
        } => messages::send_text(cx, channel, &chat, &text, &mentions, reply_to, preview).await,
        Command::FetchPreview { link } => previews::fetch(&cx.state, cx.links.clone(), link).await,
        Command::SendFile {
            chat,
            path,
            caption,
            mentions,
            reply_to,
        } => {
            let attachments = channel.attachments()?;
            let files = cx.files.clone();
            match tokio::task::spawn_blocking(move || files.prepare(&path)).await {
                Ok(Ok(file)) => {
                    messages::send_file(cx, attachments, &chat, file, caption, &mentions, reply_to)
                        .await
                }
                Ok(Err(e)) => cx.toast(localized_with(TextKey::CouldNotReadFile, e.to_string())),
                Err(e) => cx.toast(localized_with(TextKey::CouldNotReadFile, e.to_string())),
            }
        }
        Command::SendVoice {
            chat,
            samples,
            rate,
            reply_to,
        } => {
            let attachments = channel.attachments()?;
            let files = cx.files.clone();
            match tokio::task::spawn_blocking(move || files.encode_voice(&samples, rate)).await {
                Ok(Ok(file)) => {
                    messages::send_file(cx, attachments, &chat, file, String::new(), &[], reply_to)
                        .await
                }
                Ok(Err(e)) => cx.toast(localized_with(TextKey::CouldNotEncodeAudio, e.to_string())),
                Err(e) => cx.toast(localized_with(TextKey::CouldNotEncodeAudio, e.to_string())),
            }
        }
        Command::Download { chat, id } => {
            media::download(cx, channel.attachments()?, &chat, &id).await
        }
        Command::Transcribe { chat, id } => {
            transcription::run(cx, channel.attachments(), &chat, &id).await
        }
        Command::FetchAvatar { jid } => media::fetch_picture(cx, channel.pictures()?, &jid).await,
        Command::MarkRead { chat, ids } => {
            let unsent = ids.into_iter().map(|(id, sender)| UnsentRead {
                chat: chat.clone(),
                id,
                sender,
            });
            reads::send(cx, channel.read_receipts()?, unsent.collect()).await
        }
        // Needs a new connection, so whoever holds it handles this one.
        Command::NewQr => {}
        Command::AnnouncePresence => presence::announce(cx, channel.presence()?).await,
        Command::FollowContact => presence::follow_contact(cx, channel.presence()?).await,
        // What this computer keeps goes away when WhatsApp says the session ended.
        Command::LogOut => channel.log_out().await,
        Command::FetchHistory {
            chat,
            anchor,
            count,
        } => {
            let history = channel.history()?;
            if let Err(e) = history.request_history(&chat, &anchor, count).await {
                log::warn!("history request failed: {e}");
            }
        }
        Command::Edit {
            chat,
            id,
            text,
            mentions,
        } => messages::edit(cx, channel.edits()?, &chat, &id, &text, &mentions).await,
        Command::React { chat, id } => reactions::send(cx, channel.reactions()?, &chat, &id).await,
        Command::DeleteForEveryone { chat, id } => {
            messages::delete_for_everyone(cx, channel.deletions()?, &chat, &id).await
        }
        Command::DeleteForMe {
            chat,
            id,
            from_me,
            sender,
            ts,
        } => {
            messages::delete_for_me(
                cx,
                channel.deletions()?,
                &chat,
                &id,
                from_me,
                sender.as_deref(),
                ts,
            )
            .await
        }
    }
    Some(())
}
