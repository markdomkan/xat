//! WhatsApp's protocol: the connection, what it tells us (`events`) and what we ask (`client`).

mod client;
mod events;
pub mod media;
mod messages;
mod mutes;
mod reupload;

use self::client::Account;
use super::storage::data_dir;
use crate::application::Status;
use crate::application::commands::{self, Command, Context};
use crate::texts::{TextKey, localized_with};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use whatsapp_rust::prelude::*;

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
    // Periodically flush chats to disk.
    let state = cx.state.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(3)).await;
            state.lock().unwrap().save();
        }
    });

    loop {
        match session(&cx, &mut rx).await {
            // The device was unlinked from the phone: its credentials are dead, so wipe
            // them and start over with a fresh QR code.
            End::LoggedOut => {
                wipe_session();
                cx.state.lock().unwrap().status = Status::Starting;
                (cx.repaint)();
            }
            End::NewQr => {}
            End::Stop => break,
        }
    }
}

/// Why a session ended.
enum End {
    LoggedOut,
    /// The pairing codes expired and the user asked for new ones.
    NewQr,
    /// The UI went away or startup failed.
    Stop,
}

fn disconnected(cx: &Context, reason: String) {
    cx.state.lock().unwrap().status = Status::Disconnected(reason);
    (cx.repaint)();
}

/// The protocol store (device keys, sessions). Chats live separately in chats.json.
fn session_files() -> Vec<PathBuf> {
    let dir = data_dir();
    [
        "whatsapp.db",
        "whatsapp.db-wal",
        "whatsapp.db-shm",
        "whatsapp.db-journal",
    ]
    .iter()
    .map(|f| dir.join(f))
    .collect()
}

fn wipe_session() {
    for f in session_files() {
        let _ = std::fs::remove_file(f);
    }
}

/// Runs one linked-device session.
async fn session(cx: &Context, rx: &mut mpsc::UnboundedReceiver<Command>) -> End {
    let db = data_dir().join("whatsapp.db");
    let backend = match SqliteStore::new(db.to_string_lossy().as_ref()).await {
        Ok(b) => b,
        Err(e) => {
            disconnected(cx, localized_with(TextKey::DatabaseError, e.to_string()));
            return End::Stop;
        }
    };

    let mutes_synced = cx.state.lock().unwrap().data.mutes_synced;
    if !mutes_synced && let Err(e) = mutes::forget_version(&backend).await {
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
                (cx.repaint)();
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

    let end = loop {
        let cmd = tokio::select! {
            cmd = rx.recv() => cmd,
            _ = logged_out.notified() => break End::LoggedOut,
        };
        match cmd {
            None => return End::Stop,
            Some(Command::NewQr) => break End::NewQr,
            Some(cmd) => {
                let (cx, account) = (cx.clone(), account.clone());
                tokio::spawn(async move { commands::run(&cx, &account, cmd).await });
            }
        }
    };
    let _ = tokio::time::timeout(Duration::from_secs(5), handle.shutdown()).await;
    end
}
