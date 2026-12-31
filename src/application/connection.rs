//! The connection with a channel, from linking the account to logging out.

use super::AppState;
use super::login::{Request, Step};
use crate::texts::{TextKey, localized};

#[derive(Debug, Clone, Default, PartialEq)]
pub enum Status {
    #[default]
    Starting,
    /// There is no account until the user asks to link one. `by_service` if there was one and it
    /// was not the user who ended it here.
    Unlinked {
        by_service: bool,
    },
    /// The user asked to link an account, and is logging in.
    Linking(Step),
    Syncing,
    Connected,
    Disconnected(String),
    /// The account is not linked any more, and what is left of it is being deleted.
    Unlinking,
}

/// What a channel says about its connection.
#[derive(Debug)]
pub enum ConnectionEvent {
    /// There is no account, and nothing left of the last one. `by_service` if there was one and
    /// it was not the user who ended it here.
    Unlinked { by_service: bool },
    /// The channel needs this to let the user in.
    Asks(Request),
    /// The user did not do in time what the channel asked.
    AskedInVain,
    /// The account was just linked, and its chats are on their way.
    Linked,
    /// `me` are the identifiers of the user. Replies name them by the first one.
    Connected { me: Vec<String> },
    /// The connection ended. Without a reason, it is being tried again.
    Disconnected { reason: Option<String> },
    /// The account is no longer linked.
    LoggedOut,
    /// Everything that was waiting has arrived.
    UpToDate,
}

pub fn apply(st: &mut AppState, event: ConnectionEvent) {
    // The connection that is closing can still say something.
    if st.status == Status::Unlinking && !matches!(event, ConnectionEvent::Unlinked { .. }) {
        return;
    }
    match event {
        ConnectionEvent::Unlinked { by_service } => {
            st.status = Status::Unlinked { by_service };
            if by_service {
                st.toast = Some(localized(TextKey::LoggedOutTitle));
            }
        }
        ConnectionEvent::Asks(request) => st.ask(request, chrono::Utc::now().timestamp()),
        ConnectionEvent::AskedInVain => st.status = Status::Linking(Step::StartAgain),
        ConnectionEvent::Linked => st.status = Status::Syncing,
        ConnectionEvent::Connected { me } => connected(st, me),
        ConnectionEvent::Disconnected { reason: None } if st.status.is_linking() => {
            // It is tried again, and then the channel asks again.
            if st.status != Status::Linking(Step::StartAgain) {
                st.status = Status::Linking(Step::Wait);
            }
        }
        ConnectionEvent::Disconnected { reason } => {
            let reason = reason.unwrap_or_else(|| localized(TextKey::Reconnecting));
            st.status = Status::Disconnected(reason);
            st.forget_contact_online();
        }
        ConnectionEvent::LoggedOut => {
            st.clear();
            st.status = Status::Unlinking;
        }
        ConnectionEvent::UpToDate if st.status == Status::Syncing => {
            st.status = Status::Connected;
        }
        ConnectionEvent::UpToDate => {}
    }
}

fn connected(st: &mut AppState, me: Vec<String>) {
    if !me.is_empty() && st.data.people.me != me {
        st.data.people.me = me;
        st.data.dirty = true;
    }
    if st.status != Status::Syncing || !st.data.chats.is_empty() {
        st.status = Status::Connected;
    }
}

impl Status {
    fn is_linking(&self) -> bool {
        matches!(self, Self::Linking(_))
    }

    /// There is an account, or it is not known yet.
    pub fn may_have_account(&self) -> bool {
        !matches!(
            self,
            Self::Unlinked { .. } | Self::Linking(_) | Self::Unlinking
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::state;

    #[test]
    fn a_connection_that_is_closing_changes_nothing() {
        let mut st = state();
        apply(&mut st, ConnectionEvent::LoggedOut);
        apply(&mut st, ConnectionEvent::AskedInVain);
        apply(&mut st, ConnectionEvent::Disconnected { reason: None });
        assert_eq!(st.status, Status::Unlinking);
        apply(&mut st, ConnectionEvent::Unlinked { by_service: true });
        assert_eq!(st.status, Status::Unlinked { by_service: true });
        assert!(st.toast.is_some());
    }
}
