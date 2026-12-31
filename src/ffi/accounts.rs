//! The accounts of the user and their connection.

use super::Core;
use crate::application::Status;
use crate::application::accounts::Account;
use crate::application::commands::Command;
use crate::texts::localized;

#[derive(uniffi::Enum, Clone, PartialEq)]
pub enum CoreStatus {
    Starting,
    /// There is no account: `link` asks for one. `by_service` if there was one and it was not the
    /// user who ended it here.
    Unlinked {
        by_service: bool,
    },
    /// The code is on its way.
    Linking,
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
    /// What is left of the account is being deleted.
    Unlinking,
}

impl From<&Status> for CoreStatus {
    fn from(status: &Status) -> Self {
        match status {
            Status::Starting => Self::Starting,
            Status::Unlinked { by_service } => Self::Unlinked {
                by_service: *by_service,
            },
            Status::Linking => Self::Linking,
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
            Status::Unlinking => Self::Unlinking,
        }
    }
}

/// A channel, and the user's account in it if there is one.
#[derive(uniffi::Record, Clone, PartialEq)]
pub struct AccountItem {
    /// Pass it back to link the account or to log out.
    pub channel: String,
    pub name: String,
    /// `0xRRGGBB`.
    pub color: u32,
    /// What it takes to link an account.
    pub summary: String,
    /// What to do with the phone, in order, to link an account with the code on screen.
    pub link_steps: Vec<String>,
    pub status: CoreStatus,
}

impl From<&Account> for AccountItem {
    fn from(account: &Account) -> Self {
        let profile = account.profile;
        let steps = profile.link_steps.iter().copied();
        Self {
            channel: account.channel.to_string(),
            name: profile.name.to_string(),
            color: profile.color,
            summary: localized(profile.summary),
            link_steps: steps.map(localized).collect(),
            status: (&account.state().status).into(),
        }
    }
}

#[uniffi::export]
impl Core {
    pub fn accounts(&self) -> Vec<AccountItem> {
        self.accounts.iter().map(Into::into).collect()
    }

    /// Unlink this computer from an account and delete what it keeps of it. Its status goes to
    /// `Unlinking` and then to `Unlinked`.
    pub fn log_out(&self, channel: String) {
        if let Some(account) = self.accounts.of_channel(&channel) {
            account.send(Command::LogOut);
        }
    }

    /// Connect to link an account: for the first pairing codes, or for new ones after they expired.
    pub fn link(&self, channel: String) {
        if let Some(account) = self.accounts.of_channel(&channel)
            && account.state().start_linking()
        {
            account.send(Command::Link);
            (self.notify)();
        }
    }

    /// Go back to having no account, before it is linked.
    pub fn cancel_linking(&self, channel: String) {
        if let Some(account) = self.accounts.of_channel(&channel)
            && account.state().cancel_linking()
        {
            account.send(Command::CancelLinking);
            (self.notify)();
        }
    }
}
