//! The connection with a channel, from linking the account to logging out.

use super::AppState;
use crate::texts::{TextKey, localized};
use std::time::Duration;

#[derive(Debug, Clone, Default, PartialEq)]
pub enum Status {
    #[default]
    Starting,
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
    LoggedOut,
}

/// What a channel says about its connection.
#[derive(Debug)]
pub enum ConnectionEvent {
    /// A connection is on its way.
    Starting,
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
    match event {
        ConnectionEvent::Starting => st.status = Status::Starting,
        ConnectionEvent::Qr { code, lasts } => {
            st.show_qr(code, lasts, chrono::Utc::now().timestamp());
        }
        ConnectionEvent::QrExpired => st.status = Status::QrExpired,
        ConnectionEvent::Linked => st.status = Status::Syncing,
        ConnectionEvent::Connected { me } => connected(st, me),
        ConnectionEvent::Disconnected { reason } => {
            let reason = reason.unwrap_or_else(|| localized(TextKey::Reconnecting));
            st.status = Status::Disconnected(reason);
            st.forget_contact_online();
        }
        ConnectionEvent::LoggedOut => {
            st.clear();
            st.status = Status::LoggedOut;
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

impl AppState {
    fn show_qr(&mut self, code: String, lasts: Duration, now: i64) {
        let expires_at = match self.status {
            Status::Qr { expires_at, .. } => expires_at,
            _ => now + lasts.as_secs() as i64,
        };
        self.status = Status::Qr { code, expires_at };
    }

    /// Whether to connect again for new pairing codes: only once the last ones have expired.
    pub fn restart_pairing(&mut self) -> bool {
        let expired = self.status == Status::QrExpired;
        if expired {
            self.status = Status::Starting;
        }
        expired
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
        st.status = Status::Disconnected("Reconnecting…".into());
        st.show_qr("again".into(), Duration::from_secs(160), 2_000);
        assert_eq!(st.status, qr("again", 2_160));
    }

    #[test]
    fn pairing_restarts_only_after_the_codes_expire() {
        let mut st = AppState {
            status: Status::Connected,
            ..state()
        };
        assert!(!st.restart_pairing());
        assert_eq!(st.status, Status::Connected);

        st.status = Status::QrExpired;
        assert!(st.restart_pairing());
        assert_eq!(st.status, Status::Starting);
        assert!(!st.restart_pairing());
    }
}
