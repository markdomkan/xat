//! WhatsApp's protocol: the connection (`session`), what it tells us (`events`) and what we ask
//! (`client`).

mod client;
mod events;
mod ids;
mod media;
mod messages;
mod mutes;
mod reupload;
mod session;

pub use self::ids::WhatsAppIds;
pub use self::media::waveform;

use self::session::End;
use super::storage::{Folder, data_dir};
use crate::application::commands::{Command, Context};
use crate::application::connection::ConnectionEvent;
use crate::application::ports::Features;
use std::time::Duration;
use tokio::sync::mpsc;

pub const NAME: &str = "whatsapp";

pub const FEATURES: Features = Features {
    attachments: true,
    reactions: true,
    // The limits of WhatsApp.
    edit_window: Some(Duration::from_mins(15)),
    deletion_window: Some(Duration::from_hours(60)),
};

/// It was the first channel, so its files are not in a folder of their own.
/// Whether there is a session already, so Xat has been used before on this computer.
pub fn has_session(folder: &Folder) -> bool {
    folder.file(session::STORE).exists()
}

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

async fn run(cx: Context, mut orders: mpsc::UnboundedReceiver<Command>) {
    loop {
        match session::run(&cx, &mut orders).await {
            // The device was unlinked: its credentials are dead, so wipe them and start over
            // with a fresh QR code.
            End::LoggedOut { by_user } => {
                session::wipe().await;
                // WhatsApp can end a session for other reasons, and then the files stay.
                if by_user {
                    folder().clear();
                }
                cx.receive(vec![ConnectionEvent::Starting.into()]);
            }
            End::NewQr => {}
            End::Stop => break,
        }
    }
}
