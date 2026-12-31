//! What the user can ask for. Each command runs on its own and leaves its result in the state.

use super::attention::ReadMessage;
use super::login::{self, LoginOrder};
use super::ports::{Channel, LinkPreviews, MediaFiles, MessageRef, Player, Transcriber};
use super::{
    AppState, history, media, messages, presence, previews, reactions, reads, transcription,
};
use crate::domain::Recording;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::sync::Semaphore;
use tokio::sync::mpsc::UnboundedReceiver;

pub type Shared = Arc<Mutex<AppState>>;
/// Called whenever the state changed and the UI should redraw.
pub type Notify = Arc<dyn Fn() + Send + Sync>;

/// What the user wrote: a message, or the caption of a file.
#[derive(Debug, Clone, Default)]
pub struct Draft {
    pub chat: String,
    pub text: String,
    /// The people tagged in it.
    pub mentions: Vec<String>,
    /// Id of the message it answers, if any.
    pub reply_to: Option<String>,
}

pub enum Command {
    /// `preview` attaches the preview card of the first link in the text.
    Send {
        draft: Draft,
        preview: bool,
    },
    /// Build the preview of a link typed in the composer (already marked as loading).
    FetchPreview {
        link: String,
    },
    SendFile {
        path: PathBuf,
        caption: Draft,
    },
    SendVoice {
        recording: Recording,
        caption: Draft,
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
    FetchPicture {
        id: String,
    },
    /// The text of message `id` becomes the one of the draft.
    Edit {
        id: String,
        draft: Draft,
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
        message: MessageRef,
    },
    /// Ask for `count` messages older than this one.
    FetchHistory {
        before: MessageRef,
        count: u32,
    },
    MarkRead {
        chat: String,
        messages: Vec<ReadMessage>,
    },
    Login(LoginOrder),
    /// Xat came to the front or left it (already in the state).
    AnnouncePresence,
    /// Another chat was opened (already in the state): know when its contact is online.
    FollowContact,
}

/// The adapters that every channel shares.
#[derive(Clone)]
pub struct Tools {
    pub links: Arc<dyn LinkPreviews>,
    pub files: Arc<dyn MediaFiles>,
    pub player: Arc<dyn Player>,
    /// `None` if this computer cannot do it.
    pub transcriber: Option<Arc<dyn Transcriber>>,
}

/// What every command works with.
#[derive(Clone)]
pub struct Context {
    pub state: Shared,
    pub tools: Tools,
    pub repaint: Notify,
    // Limits so scrolling a long chat list doesn't fire hundreds of requests at once.
    pub pictures: Arc<Semaphore>,
    pub downloads: Arc<Semaphore>,
    /// Who we asked the channel to tell us about. Whoever tells it something about presence holds
    /// this, so an old announcement never arrives after a newer one.
    pub following: Arc<tokio::sync::Mutex<Option<String>>>,
    /// Reactions go out one by one, so the last choice is also the last to arrive.
    pub reactions: Arc<Semaphore>,
}

impl Context {
    pub fn new(state: Shared, tools: Tools, repaint: Notify) -> Self {
        Self {
            state,
            tools,
            repaint,
            pictures: Arc::new(Semaphore::new(4)),
            downloads: Arc::new(Semaphore::new(3)),
            following: Arc::default(),
            reactions: Arc::new(Semaphore::new(1)),
        }
    }

    pub fn state(&self) -> MutexGuard<'_, AppState> {
        self.state.lock().unwrap()
    }

    /// Whether the muted chats have already arrived once: from then on, only the changes do.
    pub fn has_all_mutes(&self) -> bool {
        self.state().data.mutes_synced
    }

    pub fn toast(&self, text: impl Into<String>) {
        self.state().toast = Some(text.into());
    }
}

/// Runs the commands of an account as they arrive, until Xat closes.
pub async fn serve(cx: Context, channel: Arc<dyn Channel>, mut orders: UnboundedReceiver<Command>) {
    while let Some(command) = orders.recv().await {
        // Cancelling must not overtake starting.
        let keeps_its_turn = matches!(command, Command::Login(_));
        let (cx, channel) = (cx.clone(), channel.clone());
        let running = tokio::spawn(async move { run(&cx, &*channel, command).await });
        if keeps_its_turn {
            let _ = running.await;
        }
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
        Command::Send { draft, preview } => {
            messages::send_text(cx, channel, &draft, preview).await;
        }
        Command::FetchPreview { link } => previews::fetch(cx, link).await,
        Command::SendFile { path, caption } => {
            messages::send_from_disk(cx, channel.attachments()?, path, &caption).await;
        }
        Command::SendVoice { recording, caption } => {
            messages::send_voice(cx, channel.attachments()?, recording, &caption).await;
        }
        Command::Download { chat, id } => {
            media::download(cx, channel.attachments()?, &chat, &id).await;
        }
        Command::Transcribe { chat, id } => {
            transcription::run(cx, channel.attachments(), &chat, &id).await;
        }
        Command::FetchPicture { id } => media::fetch_picture(cx, channel.pictures()?, &id).await,
        Command::MarkRead { chat, messages } => {
            reads::send(cx, channel.read_receipts()?, reads::unsent(&chat, messages)).await;
        }
        Command::Login(order) => login::obey(channel.login(), order),
        Command::AnnouncePresence => presence::announce(cx, channel.presence()?).await,
        Command::FollowContact => presence::follow_contact(cx, channel.presence()?).await,
        Command::FetchHistory { before, count } => {
            history::request(channel.history()?, &before, count).await;
        }
        Command::Edit { id, draft } => messages::edit(cx, channel.edits()?, &id, &draft).await,
        Command::React { chat, id } => reactions::send(cx, channel.reactions()?, &chat, &id).await,
        Command::DeleteForEveryone { chat, id } => {
            messages::delete_for_everyone(cx, channel.deletions()?, &chat, &id).await;
        }
        Command::DeleteForMe { message } => {
            messages::delete_for_me(cx, channel.deletions()?, &message).await;
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{FakeChannel, context};
    use tokio::sync::mpsc::unbounded_channel;

    #[tokio::test]
    async fn the_login_keeps_its_order() {
        let channel = Arc::new(FakeChannel::default());
        let (tx, orders) = unbounded_channel();
        let answers = vec!["ana".into(), "secret".into()];
        for order in [
            LoginOrder::Start,
            LoginOrder::Submit(answers),
            LoginOrder::Cancel,
            LoginOrder::LogOut,
        ] {
            tx.send(Command::Login(order)).ok().unwrap();
        }
        drop(tx);
        serve(context(), channel.clone(), orders).await;
        assert_eq!(
            channel.calls(),
            [
                "log in",
                "submit ana, secret",
                "cancel the login",
                "log out"
            ]
        );
    }
}
