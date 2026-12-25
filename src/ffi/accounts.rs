//! The accounts of the user and their connection.

use super::XatCore;
use crate::application::Status;
use crate::application::commands::Command;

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

impl From<&Status> for CoreStatus {
    fn from(status: &Status) -> Self {
        match status {
            Status::Starting => Self::Starting,
            Status::Qr { code, expires_at } => Self::Qr {
                code: code.clone(),
                expires_at: *expires_at,
            },
            Status::QrExpired => Self::QrExpired,
            Status::Syncing => Self::Syncing,
            Status::Connected => Self::Connected,
            Status::Disconnected(message) => Self::Disconnected {
                message: message.clone(),
            },
            Status::LoggedOut => Self::LoggedOut,
        }
    }
}

/// The user's account in a channel.
#[derive(uniffi::Record, Clone, PartialEq)]
pub struct AccountItem {
    /// Pass it back to log out or to ask for another QR code.
    pub channel: String,
    pub status: CoreStatus,
}

#[uniffi::export]
impl XatCore {
    pub fn accounts(&self) -> Vec<AccountItem> {
        self.accounts
            .iter()
            .map(|account| AccountItem {
                channel: account.channel.to_string(),
                status: (&account.state().status).into(),
            })
            .collect()
    }

    /// Unlink this computer from an account and delete what it keeps of it. Its status goes to
    /// `LoggedOut` and then shows a new QR code.
    pub fn log_out(&self, channel: String) {
        if let Some(account) = self.accounts.of_channel(&channel) {
            account.send(Command::LogOut);
        }
    }

    /// Connect again for new pairing codes, after the last ones expired.
    pub fn new_qr(&self, channel: String) {
        if let Some(account) = self.accounts.of_channel(&channel)
            && account.state().restart_pairing()
        {
            account.send(Command::NewQr);
            (self.notify)();
        }
    }
}
