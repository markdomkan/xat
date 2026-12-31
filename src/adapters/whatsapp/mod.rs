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
use crate::application::accounts::Profile;
use crate::application::commands::{Command, Context};
use crate::application::connection::ConnectionEvent;
use crate::application::ports::Features;
use crate::texts::TextKey;
use std::time::Duration;
use tokio::sync::mpsc;

pub const NAME: &str = "whatsapp";

pub const PROFILE: Profile = Profile {
    name: "WhatsApp",
    color: 0x25_B0_74,
    summary: TextKey::LinkWithPhone,
    link_steps: &[
        TextKey::LinkStepOpen,
        TextKey::LinkStepDevices,
        TextKey::LinkStepScan,
    ],
    log_out_warning: TextKey::LogOutWarning,
    log_out_offline: TextKey::LogOutOffline,
};

pub const FEATURES: Features = Features {
    attachments: true,
    reactions: true,
    // The limits of WhatsApp.
    edit_window: Some(Duration::from_mins(15)),
    deletion_window: Some(Duration::from_hours(60)),
};

/// Whether there is a session already, so Xat has been used before on this computer.
pub fn has_session(folder: &Folder) -> bool {
    folder.file(session::STORE).exists()
}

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

async fn run(cx: Context, mut orders: mpsc::UnboundedReceiver<Command>) {
    let mut connects = session::is_linked(&folder()).await;
    let mut by_service = false;
    loop {
        if !connects {
            cx.receive(vec![ConnectionEvent::Unlinked { by_service }.into()]);
            if !asked_to_link(&mut orders).await {
                break;
            }
        }
        let end = session::run(&cx, &mut orders).await;
        connects = matches!(end, End::NewCodes);
        by_service = matches!(end, End::LoggedOut { by_user: false });
        match end {
            // The device was unlinked: its credentials are dead.
            End::LoggedOut { by_user } => {
                session::wipe().await;
                // WhatsApp can end a session for other reasons, and then the files stay.
                if by_user {
                    folder().clear();
                }
            }
            End::Cancelled => session::wipe().await,
            End::NewCodes => {}
            End::Stop => break,
        }
    }
}

/// Waits until the user wants to link an account. Without one, nothing else can be done. `false`
/// if the UI went away.
async fn asked_to_link(orders: &mut mpsc::UnboundedReceiver<Command>) -> bool {
    while let Some(order) = orders.recv().await {
        if matches!(order, Command::Link) {
            return true;
        }
    }
    false
}
