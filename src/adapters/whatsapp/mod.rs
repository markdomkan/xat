//! WhatsApp's protocol: the connection, what it tells us (`events`) and what we ask (`client`).

mod client;
mod events;
mod ids;
pub mod media;
mod messages;
mod mutes;
mod reupload;

pub use self::ids::WhatsAppIds;

use self::client::Account;
use super::storage::{Folder, data_dir};
use crate::application::commands::{self, Command, Context};
use crate::application::incoming::Incoming;
use crate::application::ports::Features;
use crate::application::presence;
use crate::texts::{TextKey, localized_with};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::time::MissedTickBehavior;
use whatsapp_rust::prelude::*;

/// Contacts stop seeing us online after a while unless we say it again. WhatsApp does not say how
/// long that is, and other clients report as little as ten seconds.
const ONLINE_EVERY: Duration = Duration::from_secs(10);

pub const NAME: &str = "whatsapp";

pub const FEATURES: Features = Features {
    attachments: true,
    edits: true,
    deletions: true,
    reactions: true,
};

/// It was the first channel, so its files are not in a folder of their own.
pub fn folder() -> Folder {
    Folder::new(data_dir())
}

/// Connects on its own thread and runs the commands sent to it.
pub fn spawn(cx: Context) -> mpsc::UnboundedSender<Command> {
    let (tx, rx) = mpsc::unbounded_channel();
    std::thread::Builder::new()
        .name("whatsapp".into())
        .spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .expect("tokio runtime");
            rt.block_on(run(cx, rx));
        })
        .expect("spawn backend thread");
    tx
}

async fn run(cx: Context, mut rx: mpsc::UnboundedReceiver<Command>) {
    loop {
        match session(&cx, &mut rx).await {
            // The device was unlinked: its credentials are dead, so wipe them and start over
            // with a fresh QR code.
            End::LoggedOut(by) => {
                wipe_session().await;
                // Only when the user asked for it: WhatsApp can end a session for other reasons.
                if by == LogOut::ByUser {
                    folder().clear();
                }
                cx.receive(vec![Incoming::Starting]);
            }
            End::NewQr => {}
            End::Stop => break,
        }
    }
}

/// Why a session ended.
enum End {
    LoggedOut(LogOut),
    /// The pairing codes expired and the user asked for new ones.
    NewQr,
    /// The UI went away or startup failed.
    Stop,
}

fn disconnected(cx: &Context, reason: String) {
    let reason = Some(reason);
    cx.receive(vec![Incoming::Disconnected { reason }]);
}

/// The protocol store (device keys, sessions). The chats are apart, in `chats_db`.
fn session_files() -> Vec<PathBuf> {
    let folder = folder();
    [
        "whatsapp.db",
        "whatsapp.db-wal",
        "whatsapp.db-shm",
        "whatsapp.db-journal",
    ]
    .iter()
    .map(|f| folder.file(f))
    .collect()
}

/// Delete the credentials. Windows refuses while the database is still open, and the tasks of the
/// session that ended can take a moment to close it: try for a while.
async fn wipe_session() {
    for file in session_files() {
        for _ in 0..50 {
            match std::fs::remove_file(&file) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
                _ => break,
            }
        }
    }
}

/// Who ended a session by logging out.
#[derive(PartialEq)]
enum LogOut {
    ByUser,
    ByWhatsApp,
}

/// Runs one linked-device session.
async fn session(cx: &Context, rx: &mut mpsc::UnboundedReceiver<Command>) -> End {
    let db = folder().file("whatsapp.db");
    let backend = match SqliteStore::new(db.to_string_lossy().as_ref()).await {
        Ok(b) => b,
        Err(e) => {
            disconnected(cx, localized_with(TextKey::DatabaseError, e.to_string()));
            return End::Stop;
        }
    };

    if !cx.has_all_mutes()
        && let Err(e) = mutes::forget_version(&backend).await
    {
        log::warn!("the muted chats will not be asked for: {e}");
    }

    let logged_out = Arc::new(tokio::sync::Notify::new());
    let ev_logged_out = logged_out.clone();
    let ev_cx = cx.clone();
    let bot = Bot::builder()
        .with_backend(backend)
        .with_push_name("Xat")
        .on_event(move |event, client| {
            let cx = ev_cx.clone();
            let logged_out = ev_logged_out.clone();
            async move {
                if matches!(*event, Event::LoggedOut(_)) {
                    logged_out.notify_one();
                }
                events::handle(&cx, &event, &client).await;
            }
        })
        .build()
        .await;

    let bot = match bot {
        Ok(b) => b,
        Err(e) => {
            disconnected(cx, localized_with(TextKey::StartupError, e.to_string()));
            return End::Stop;
        }
    };
    let handle = bot.spawn();
    let account = Account(handle.client());

    let mut asked = false;
    let mut online_again = tokio::time::interval(ONLINE_EVERY);
    online_again.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let end = loop {
        let cmd = tokio::select! {
            cmd = rx.recv() => cmd,
            _ = online_again.tick() => {
                let (cx, account) = (cx.clone(), account.clone());
                tokio::spawn(async move { presence::keep_online(&cx, &account).await });
                continue;
            }
            _ = logged_out.notified() => {
                break End::LoggedOut(if asked { LogOut::ByUser } else { LogOut::ByWhatsApp });
            }
        };
        match cmd {
            None => return End::Stop,
            Some(Command::NewQr) => break End::NewQr,
            // Not on its own task: the library has to close its database before we delete it.
            Some(Command::LogOut) => {
                commands::run(cx, &account, Command::LogOut).await;
                asked = true;
            }
            Some(cmd) => {
                let (cx, account) = (cx.clone(), account.clone());
                tokio::spawn(async move { commands::run(&cx, &account, cmd).await });
            }
        }
    };
    let _ = tokio::time::timeout(Duration::from_secs(5), handle.shutdown()).await;
    end
}
