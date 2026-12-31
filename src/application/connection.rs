//! The connection with a channel, from linking the account to logging out.

use super::AppState;
use crate::texts::{TextKey, localized};
use std::time::Duration;

#[derive(Debug, Clone, Default, PartialEq)]
pub enum Status {
    #[default]
    Starting,
    /// There is no account until the user asks to link one. `by_service` if there was one and it
    /// was not the user who ended it here.
    Unlinked {
        by_service: bool,
    },
    /// The user asked to link an account, and the code is on its way.
    Linking,
    /// Waiting for the user to scan this code with their phone. `expires_at` is the Unix time,
    /// by this computer's clock, when no more codes will come.
    Qr {
        code: String,
        expires_at: i64,
    },
    /// Nobody scanned in time and the channel closed the connection.
    QrExpired,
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
    /// A code to link the account. Each one replaces the last on screen; `lasts` is how long
    /// they will go on coming, counted from the first one.
    Qr { code: String, lasts: Duration },
    /// Nobody scanned a code in time.
    QrExpired,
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
        ConnectionEvent::Qr { code, lasts } => {
            st.show_qr(code, lasts, chrono::Utc::now().timestamp());
        }
        ConnectionEvent::QrExpired => st.status = Status::QrExpired,
        ConnectionEvent::Linked => st.status = Status::Syncing,
        ConnectionEvent::Connected { me } => connected(st, me),
        // It is tried again, and then another code comes.
        ConnectionEvent::Disconnected { reason: None } if st.status.is_pairing() => {
            if st.status != Status::QrExpired {
                st.status = Status::Linking;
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
    /// The user asked to link an account, and it is not linked yet.
    fn is_pairing(&self) -> bool {
        matches!(self, Self::Linking | Self::Qr { .. } | Self::QrExpired)
    }

    /// There is an account, or it is not known yet.
    pub fn may_have_account(&self) -> bool {
        !self.is_pairing() && !matches!(self, Self::Unlinked { .. } | Self::Unlinking)
    }
}

impl AppState {
    fn show_qr(&mut self, code: String, lasts: Duration, now: i64) {
        let expires_at = match self.status {
            Status::Qr { expires_at, .. } => expires_at,
            _ => now + lasts.as_secs() as i64,
        };
        self.status = Status::Qr { code, expires_at };
    }

    /// Whether to connect for pairing codes: only without an account, or once the last codes have
    /// expired.
    pub fn start_linking(&mut self) -> bool {
        let can_link = matches!(self.status, Status::Unlinked { .. } | Status::QrExpired);
        if can_link {
            self.status = Status::Linking;
        }
        can_link
    }

    /// Whether to stop linking an account: only while it is not linked yet.
    pub fn cancel_linking(&mut self) -> bool {
        let is_pairing = self.status.is_pairing();
        if is_pairing {
            self.status = Status::Unlinking;
        }
        is_pairing
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::state;

    #[test]
    fn the_codes_of_one_connection_share_a_deadline() {
        let mut st = state();
        let qr = |code: &str, expires_at| Status::Qr {
            code: code.into(),
            expires_at,
        };
        st.show_qr("first".into(), Duration::from_secs(160), 1_000);
        assert_eq!(st.status, qr("first", 1_160));
        st.show_qr("second".into(), Duration::from_secs(20), 1_060);
        assert_eq!(st.status, qr("second", 1_160));

        // A new connection starts its own.
        apply(&mut st, ConnectionEvent::Disconnected { reason: None });
        assert_eq!(st.status, Status::Linking);
        st.show_qr("again".into(), Duration::from_secs(160), 2_000);
        assert_eq!(st.status, qr("again", 2_160));
    }

    #[test]
    fn linking_starts_without_an_account_or_after_the_codes_expire() {
        let mut st = state();
        for (status, can_link) in [
            (Status::Starting, false),
            (Status::Unlinked { by_service: false }, true),
            (Status::Linking, false),
            (Status::QrExpired, true),
            (Status::Connected, false),
            (Status::Unlinking, false),
        ] {
            st.status = status.clone();
            assert_eq!(st.start_linking(), can_link, "{status:?}");
            let after = if can_link { Status::Linking } else { status };
            assert_eq!(st.status, after);
        }
    }

    #[test]
    fn only_an_account_that_is_not_linked_yet_can_be_cancelled() {
        let mut st = state();
        let qr = Status::Qr {
            code: "code".into(),
            expires_at: 0,
        };
        for (status, can_cancel) in [
            (Status::Starting, false),
            (Status::Linking, true),
            (qr, true),
            (Status::QrExpired, true),
            (Status::Syncing, false),
            (Status::Connected, false),
            (Status::Disconnected("offline".into()), false),
        ] {
            st.status = status.clone();
            assert_eq!(st.cancel_linking(), can_cancel, "{status:?}");
            let after = if can_cancel {
                Status::Unlinking
            } else {
                status
            };
            assert_eq!(st.status, after);
        }
    }

    #[test]
    fn a_connection_that_is_closing_changes_nothing() {
        let mut st = state();
        apply(&mut st, ConnectionEvent::LoggedOut);
        let late = ConnectionEvent::Qr {
            code: "late".into(),
            lasts: Duration::from_secs(20),
        };
        apply(&mut st, late);
        apply(&mut st, ConnectionEvent::Disconnected { reason: None });
        assert_eq!(st.status, Status::Unlinking);
        apply(&mut st, ConnectionEvent::Unlinked { by_service: true });
        assert_eq!(st.status, Status::Unlinked { by_service: true });
        assert!(st.toast.is_some());
    }
}
