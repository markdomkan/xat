//! WhatsApp's protocol: the connection (`session`), what it tells us (`events`) and what we ask
//! (`client`).

mod client;
mod events;
mod ids;
mod login;
mod media;
mod messages;
mod mutes;
mod reupload;
mod session;

pub use self::ids::WhatsAppIds;
pub use self::media::waveform;

use self::login::PhoneLogin;
use self::session::End;
use super::storage::{Folder, data_dir};
use crate::application::accounts::Profile;
use crate::application::commands::Context;
use crate::application::connection::ConnectionEvent;
use crate::application::login::LoginOrder;
use crate::application::ports::{Channel, ChannelError, Features};
use crate::texts::TextKey;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, watch};
use whatsapp_rust::prelude::Client;

pub const NAME: &str = "whatsapp";

pub const PROFILE: Profile = Profile {
    name: "WhatsApp",
    color: 0x25_B0_74,
    summary: TextKey::LinkWithPhone,
    link_title: TextKey::LinkTitle,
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

/// The account, linked or not. There is a client only while there is a connection.
pub struct WhatsApp {
    login: PhoneLogin,
    connection: watch::Receiver<Connection>,
}

enum Connection {
    /// The client is on its way.
    Starting,
    Open(Arc<Client>),
    Closed,
}

impl WhatsApp {
    /// What is asked while the connection starts waits for it.
    async fn client(&self) -> Result<Arc<Client>, ChannelError> {
        let mut connection = self.connection.clone();
        let started = connection.wait_for(|now| !matches!(now, Connection::Starting));
        match started.await.as_deref() {
            Ok(Connection::Open(client)) => Ok(client.clone()),
            _ => Err(ChannelError("not connected".into())),
        }
    }
}

/// Connects if the account is linked, or waits for the user to link it.
pub fn connect(cx: Context) -> Arc<dyn Channel> {
    let (orders_to, orders) = mpsc::unbounded_channel();
    let (connection_to, connection) = watch::channel(Connection::Starting);
    let channel = Arc::new(WhatsApp {
        login: PhoneLogin(orders_to),
        connection,
    });
    tokio::spawn(run(cx, channel.clone(), orders, connection_to));
    channel
}

async fn run(
    cx: Context,
    channel: Arc<WhatsApp>,
    mut orders: mpsc::UnboundedReceiver<LoginOrder>,
    connection: watch::Sender<Connection>,
) {
    let mut connects = session::is_linked(&folder()).await;
    let mut by_service = false;
    loop {
        if !connects {
            connection.send_replace(Connection::Closed);
            cx.receive(vec![ConnectionEvent::Unlinked { by_service }.into()]);
            if !asked_to_link(&mut orders).await {
                break;
            }
        }
        connection.send_replace(Connection::Starting);
        let end = session::run(&cx, &channel, &mut orders, &connection).await;
        // Its client has to go before its files.
        connection.send_replace(Connection::Closed);
        connects = matches!(end, End::Again);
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
            End::Again => {}
            End::Stop => break,
        }
    }
}

/// Waits until the user wants to link an account. Without one, nothing else can be done. `false`
/// if the UI went away.
async fn asked_to_link(orders: &mut mpsc::UnboundedReceiver<LoginOrder>) -> bool {
    while let Some(order) = orders.recv().await {
        if order == LoginOrder::Start {
            return true;
        }
    }
    false
}
