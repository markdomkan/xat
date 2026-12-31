//! The accounts of the user and their connection.

use super::Core;
use crate::application::Status;
use crate::application::accounts::Account;
use crate::application::commands::Command;
use crate::application::login::{Field, LoginOrder, Step};
use crate::texts::{TextKey, localized};

#[derive(uniffi::Enum, Clone, PartialEq)]
pub enum CoreStatus {
    Starting,
    /// There is no account: `link` asks for one. `by_service` if there was one and it was not the
    /// user who ended it here.
    Unlinked {
        by_service: bool,
    },
    /// The user is logging in.
    Linking {
        step: LoginStep,
    },
    Syncing,
    Connected,
    Disconnected {
        message: String,
    },
    /// What is left of the account is being deleted.
    Unlinking,
}

/// What to show to who is logging in.
#[derive(uniffi::Enum, Clone, PartialEq)]
pub enum LoginStep {
    /// The channel is getting ready.
    Wait,
    /// A code to scan with another device. `expires_at` is a Unix time in seconds.
    Scan { code: String, expires_at: i64 },
    /// A form to fill in: `submit_login` sends it. `error` is why the last answers are not enough,
    /// and `is_sending` that the channel is looking at them.
    Fill {
        fields: Vec<LoginField>,
        error: Option<String>,
        is_sending: bool,
    },
    /// It was too late: `link` starts again.
    StartAgain,
}

#[derive(uniffi::Record, Clone, PartialEq)]
pub struct LoginField {
    /// It says itself when it can be left empty.
    pub label: String,
    /// Not to be seen on screen.
    pub is_secret: bool,
}

impl From<&Field> for LoginField {
    fn from(field: &Field) -> Self {
        Self {
            label: localized(field.label),
            is_secret: field.is_secret,
        }
    }
}

impl From<&Step> for LoginStep {
    fn from(step: &Step) -> Self {
        match step {
            Step::Wait => Self::Wait,
            Step::Scan { code, expires_at } => Self::Scan {
                code: code.clone(),
                expires_at: *expires_at,
            },
            Step::Fill { form, is_sending } => Self::Fill {
                fields: form.fields.iter().map(Into::into).collect(),
                error: form.error.map(localized),
                is_sending: *is_sending,
            },
            Step::StartAgain => Self::StartAgain,
        }
    }
}

impl From<&Status> for CoreStatus {
    fn from(status: &Status) -> Self {
        match status {
            Status::Starting => Self::Starting,
            Status::Unlinked { by_service } => Self::Unlinked {
                by_service: *by_service,
            },
            Status::Linking(step) => Self::Linking { step: step.into() },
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
    pub link_title: String,
    /// What the user has to do to link an account, in order.
    pub link_steps: Vec<String>,
    pub status: CoreStatus,
    /// The status in words.
    pub status_text: String,
    /// What logging out does, to confirm it.
    pub log_out_warning: String,
}

impl From<&Account> for AccountItem {
    fn from(account: &Account) -> Self {
        let (profile, st) = (account.profile, account.state());
        let status = &st.status;
        let steps = profile.link_steps.iter().copied();
        Self {
            channel: account.channel.to_string(),
            name: profile.name.to_string(),
            color: profile.color,
            summary: localized(profile.summary),
            link_title: localized(profile.link_title),
            link_steps: steps.map(localized).collect(),
            status: status.into(),
            status_text: status_text(status),
            log_out_warning: profile.log_out_warning(status),
        }
    }
}

fn status_text(status: &Status) -> String {
    let key = match status {
        Status::Disconnected(message) => return message.clone(),
        Status::Starting => TextKey::Starting,
        Status::Unlinked { by_service: true } => TextKey::LoggedOutTitle,
        Status::Unlinked { by_service: false } | Status::Linking(_) => TextKey::ChannelNotLinked,
        Status::Syncing => TextKey::SyncingChats,
        Status::Connected => TextKey::ChannelConnected,
        Status::Unlinking => TextKey::ChannelUnlinking,
    };
    localized(key)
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
            account.send(Command::Login(LoginOrder::LogOut));
        }
    }

    /// Start logging in to link an account, or start again.
    pub fn link(&self, channel: String) {
        if let Some(account) = self.accounts.of_channel(&channel)
            && account.state().start_linking()
        {
            account.send(Command::Login(LoginOrder::Start));
            (self.notify)();
        }
    }

    /// Log in with what the user wrote in each field of the form, in the same order.
    pub fn submit_login(&self, channel: String, answers: Vec<String>) {
        if let Some(account) = self.accounts.of_channel(&channel) {
            if account.state().submit_login(&answers) {
                account.send(Command::Login(LoginOrder::Submit(answers)));
            }
            (self.notify)();
        }
    }

    /// Go back to having no account, before it is linked.
    pub fn cancel_linking(&self, channel: String) {
        if let Some(account) = self.accounts.of_channel(&channel)
            && account.state().cancel_linking()
        {
            account.send(Command::Login(LoginOrder::Cancel));
            (self.notify)();
        }
    }
}
