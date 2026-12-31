//! One connection of this computer as a linked device, from the start to its end.

use super::events::Listener;
use super::media::Thumbnails;
use super::{Connection, WhatsApp, folder, mutes};
use crate::adapters::storage::Folder;
use crate::application::commands::Context;
use crate::application::connection::ConnectionEvent;
use crate::application::login::LoginOrder;
use crate::application::presence;
use crate::texts::{TextKey, localized_with};
use std::io::ErrorKind;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::{Notify, watch};
use tokio::time::{MissedTickBehavior, timeout};
use whatsapp_rust::prelude::*;
use whatsapp_rust::store::DeviceStore;

/// Contacts stop seeing us online after a while unless we say it again. WhatsApp does not say how
/// long that is, and other clients report as little as ten seconds.
const ONLINE_EVERY: Duration = Duration::from_secs(10);
/// How long the library can take to close.
const SHUTDOWN: Duration = Duration::from_secs(5);

/// The protocol store (device keys, sessions). The chats are apart, in `chats_db`.
pub(super) const STORE: &str = "whatsapp.db";
/// What SQLite adds to the name of the files that go with it.
const STORE_SUFFIXES: [&str; 4] = ["", "-wal", "-shm", "-journal"];

/// Why a session ended.
pub enum End {
    LoggedOut {
        by_user: bool,
    },
    /// The pairing codes expired and the user asked for new ones.
    Again,
    /// The user went back before linking the account.
    Cancelled,
    /// The UI went away or startup failed.
    Stop,
}

/// Whether an account was linked and has not been unlinked since. The file alone does not say it:
/// it is there from the first pairing code.
pub async fn is_linked(folder: &Folder) -> bool {
    let store = folder.file(STORE);
    if !store.exists() {
        return false;
    }
    let device = match SqliteStore::new(store.to_string_lossy().as_ref()).await {
        Ok(store) => store.load().await.map_err(|e| e.to_string()),
        Err(e) => Err(e.to_string()),
    };
    device.map_or_else(
        |e| {
            // Connecting will find the same error, and tells the user.
            log::error!("could not read the session: {e}");
            true
        },
        |device| device.is_some_and(|device| device.pn.is_some()),
    )
}

/// Connects, and stays until something ends the session. `connection` gets its client.
pub async fn run(
    cx: &Context,
    channel: &Arc<WhatsApp>,
    orders: &mut UnboundedReceiver<LoginOrder>,
    connection: &watch::Sender<Connection>,
) -> End {
    let logged_out = Arc::new(Notify::new());
    let listener = Listener {
        cx: cx.clone(),
        thumbnails: Thumbnails(folder()),
        channel: channel.clone(),
    };
    let bot = match build(listener, logged_out.clone()).await {
        Ok(bot) => bot,
        Err(reason) => {
            let reason = Some(reason);
            cx.receive(vec![ConnectionEvent::Disconnected { reason }.into()]);
            return End::Stop;
        }
    };
    let handle = bot.spawn();
    let end = {
        let client = handle.client();
        connection.send_replace(Connection::Open(client.clone()));
        obey(cx, channel, orders, &client, &logged_out).await
    };
    if !matches!(end, End::Stop) {
        let _ = timeout(SHUTDOWN, handle.shutdown()).await;
    }
    end
}

/// The library, ready to connect. An error is for the user.
async fn build(listener: Listener, logged_out: Arc<Notify>) -> Result<Bot, String> {
    let store = folder().file(STORE);
    let store = SqliteStore::new(store.to_string_lossy().as_ref()).await;
    let store = store.map_err(|e| localized_with(TextKey::DatabaseError, e.to_string()))?;
    if !listener.cx.has_all_mutes()
        && let Err(e) = mutes::forget_version(&store).await
    {
        log::warn!("the muted chats will not be asked for: {e}");
    }
    let bot = Bot::builder()
        .with_backend(store)
        .with_push_name("Xat")
        .on_event(move |event, client| {
            let (listener, logged_out) = (listener.clone(), logged_out.clone());
            async move {
                if matches!(*event, Event::LoggedOut(_)) {
                    logged_out.notify_one();
                }
                listener.handle(&event, &client).await;
            }
        })
        .build()
        .await;
    bot.map_err(|e| localized_with(TextKey::StartupError, e.to_string()))
}

async fn obey(
    cx: &Context,
    channel: &Arc<WhatsApp>,
    orders: &mut UnboundedReceiver<LoginOrder>,
    client: &Arc<Client>,
    logged_out: &Notify,
) -> End {
    let mut by_user = false;
    let mut online_again = tokio::time::interval(ONLINE_EVERY);
    online_again.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        let order = tokio::select! {
            order = orders.recv() => order,
            _ = online_again.tick() => {
                let (cx, channel) = (cx.clone(), channel.clone());
                tokio::spawn(async move { presence::keep_online(&cx, &*channel).await });
                continue;
            }
            () = logged_out.notified() => return End::LoggedOut { by_user },
        };
        match order {
            None => return End::Stop,
            Some(LoginOrder::Start) => return End::Again,
            Some(LoginOrder::Cancel) => return End::Cancelled,
            // Not on its own task: the library has to close its database before we delete it.
            Some(LoginOrder::LogOut) => {
                client.logout().await;
                by_user = true;
            }
        }
    }
}

/// Delete the credentials.
pub async fn wipe() {
    for suffix in STORE_SUFFIXES {
        delete(&folder().file(&format!("{STORE}{suffix}"))).await;
    }
}

/// Windows refuses while the database is still open, and the tasks of the session that ended can
/// take a moment to close it: try for a while.
async fn delete(file: &Path) {
    for _ in 0..50 {
        match std::fs::remove_file(file) {
            Err(e) if e.kind() != ErrorKind::NotFound => {
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            _ => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn an_account_is_linked_once_its_code_was_scanned() {
        let dir = tempfile::tempdir().unwrap();
        let folder = Folder::new(dir.path().into());
        assert!(!is_linked(&folder).await);
        assert!(!folder.file(STORE).exists());

        let file = folder.file(STORE);
        let store = SqliteStore::new(&file.to_string_lossy()).await.unwrap();
        store.create().await.unwrap();
        assert!(!is_linked(&folder).await);

        let mut device = store.load().await.unwrap().unwrap();
        device.pn = Some("34600000001@s.whatsapp.net".parse().unwrap());
        store.save(&device).await.unwrap();
        assert!(is_linked(&folder).await);
    }
}
