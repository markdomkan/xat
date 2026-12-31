//! Letting the user into a channel, and out of it. Each channel has its own way (`ports::Login`):
//! it says what it needs from the user, and the apps show it without knowing which channel asks.
//! Another way to log in is one more `Request`.

use super::ports::Login;
use super::{AppState, Status};
use std::time::Duration;

/// What the user does about their account in a channel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LoginOrder {
    /// The first time, or again after it was too late (already in the state).
    Start,
    /// They do not want to log in after all (already in the state).
    Cancel,
    LogOut,
}

/// What a channel asks of the user to let them in.
#[derive(Debug)]
pub enum Request {
    /// Scan this code with a device that is already in. Each one replaces the last on screen;
    /// `lasts` is how long they will go on coming, counted from the first one.
    Scan { code: String, lasts: Duration },
}

/// What the user has to do now to log in.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// Nothing: the channel is getting ready.
    Wait,
    /// Scan this code. `expires_at` is the Unix time, by this computer's clock, when no more codes
    /// will come.
    Scan { code: String, expires_at: i64 },
    /// Start again: they did not do it in time.
    StartAgain,
}

pub fn obey(login: &dyn Login, order: LoginOrder) {
    match order {
        LoginOrder::Start => login.start(),
        LoginOrder::Cancel => login.cancel(),
        LoginOrder::LogOut => login.log_out(),
    }
}

impl AppState {
    pub(super) fn ask(&mut self, request: Request, now: i64) {
        let step = match request {
            Request::Scan { code, lasts } => {
                let expires_at = match self.status {
                    Status::Linking(Step::Scan { expires_at, .. }) => expires_at,
                    _ => now + lasts.as_secs() as i64,
                };
                Step::Scan { code, expires_at }
            }
        };
        self.status = Status::Linking(step);
    }

    /// Whether to start logging in: only without an account, or once it was too late.
    pub fn start_linking(&mut self) -> bool {
        let can_link = matches!(
            self.status,
            Status::Unlinked { .. } | Status::Linking(Step::StartAgain)
        );
        if can_link {
            self.status = Status::Linking(Step::Wait);
        }
        can_link
    }

    /// Whether to stop logging in: only while the user is not in yet.
    pub fn cancel_linking(&mut self) -> bool {
        let is_linking = matches!(self.status, Status::Linking(_));
        if is_linking {
            self.status = Status::Unlinking;
        }
        is_linking
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::connection::{ConnectionEvent, apply};
    use crate::testing::state;

    fn scan(code: &str, seconds: u64) -> Request {
        Request::Scan {
            code: code.into(),
            lasts: Duration::from_secs(seconds),
        }
    }

    fn scanning(code: &str, expires_at: i64) -> Status {
        Status::Linking(Step::Scan {
            code: code.into(),
            expires_at,
        })
    }

    #[test]
    fn the_codes_of_one_connection_share_a_deadline() {
        let mut st = state();
        st.ask(scan("first", 160), 1_000);
        assert_eq!(st.status, scanning("first", 1_160));
        st.ask(scan("second", 20), 1_060);
        assert_eq!(st.status, scanning("second", 1_160));

        // A new connection starts its own.
        apply(&mut st, ConnectionEvent::Disconnected { reason: None });
        assert_eq!(st.status, Status::Linking(Step::Wait));
        st.ask(scan("again", 160), 2_000);
        assert_eq!(st.status, scanning("again", 2_160));
    }

    #[test]
    fn linking_starts_without_an_account_or_after_it_was_too_late() {
        let mut st = state();
        for (status, can_link) in [
            (Status::Starting, false),
            (Status::Unlinked { by_service: false }, true),
            (Status::Linking(Step::Wait), false),
            (Status::Linking(Step::StartAgain), true),
            (Status::Connected, false),
            (Status::Unlinking, false),
        ] {
            st.status = status.clone();
            assert_eq!(st.start_linking(), can_link, "{status:?}");
            let after = if can_link {
                Status::Linking(Step::Wait)
            } else {
                status
            };
            assert_eq!(st.status, after);
        }
    }

    #[test]
    fn only_an_account_that_is_not_linked_yet_can_be_cancelled() {
        let mut st = state();
        for (status, can_cancel) in [
            (Status::Starting, false),
            (Status::Linking(Step::Wait), true),
            (scanning("code", 0), true),
            (Status::Linking(Step::StartAgain), true),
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
}
