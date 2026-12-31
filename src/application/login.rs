//! Letting the user into a channel, and out of it. Each channel has its own way (`ports::Login`):
//! it says what it needs from the user, and the apps show it without knowing which channel asks.
//! Another way to log in is one more `Request`.

use super::ports::Login;
use super::{AppState, Status};
use crate::texts::TextKey;
use std::time::Duration;

/// What the user does about their account in a channel.
pub enum LoginOrder {
    /// The first time, or again after it was too late (already in the state).
    Start,
    /// They do not want to log in after all (already in the state).
    Cancel,
    LogOut,
    /// What they wrote in each field of the form (it is being sent, already in the state).
    Submit(Vec<String>),
}

/// What the user has to write to get in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Form {
    pub fields: &'static [Field],
    /// Why what they wrote last is not enough.
    pub error: Option<TextKey>,
}

#[derive(Debug, PartialEq)]
pub struct Field {
    pub label: TextKey,
    /// Not to be seen on screen.
    pub is_secret: bool,
    pub is_optional: bool,
}

impl Form {
    fn is_filled_with(&self, answers: &[String]) -> bool {
        let is_filled =
            |(field, answer): (&Field, &String)| field.is_optional || !answer.trim().is_empty();
        answers.len() == self.fields.len() && self.fields.iter().zip(answers).all(is_filled)
    }
}

/// What a channel asks of the user to let them in.
#[derive(Debug)]
pub enum Request {
    /// Scan this code with a device that is already in. Each one replaces the last on screen;
    /// `lasts` is how long they will go on coming, counted from the first one.
    Scan { code: String, lasts: Duration },
    /// Fill in this form. Again, with its error, if what they wrote does not let them in.
    // The channels that ask for one are only in the debug builds.
    #[cfg_attr(not(debug_assertions), expect(dead_code))]
    Fill(Form),
}

/// What the user has to do now to log in.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// Nothing: the channel is getting ready.
    Wait,
    /// Scan this code. `expires_at` is the Unix time, by this computer's clock, when no more codes
    /// will come.
    Scan { code: String, expires_at: i64 },
    /// Fill in this form. It stays on screen while the channel looks at the answers (`is_sending`).
    Fill { form: Form, is_sending: bool },
    /// Start again: they did not do it in time.
    StartAgain,
}

pub fn obey(login: &dyn Login, order: LoginOrder) {
    match order {
        LoginOrder::Start => login.start(),
        LoginOrder::Cancel => login.cancel(),
        LoginOrder::LogOut => login.log_out(),
        LoginOrder::Submit(answers) => login.submit(answers),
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
            Request::Fill(form) => Step::Fill {
                form,
                is_sending: false,
            },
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

    /// Whether to give the channel what the user wrote: only once, and with nothing missing.
    pub fn submit_login(&mut self, answers: &[String]) -> bool {
        let Status::Linking(Step::Fill { form, is_sending }) = &mut self.status else {
            return false;
        };
        if *is_sending {
            return false;
        }
        *is_sending = form.is_filled_with(answers);
        form.error = (!*is_sending).then_some(TextKey::LoginIncomplete);
        *is_sending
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
    fn a_form_is_sent_once_and_with_nothing_missing() {
        const FIELDS: &[Field] = &[
            Field {
                label: TextKey::LoginName,
                is_secret: false,
                is_optional: false,
            },
            Field {
                label: TextKey::LoginPassword,
                is_secret: true,
                is_optional: true,
            },
        ];
        let filling = |error, is_sending| {
            let form = Form {
                fields: FIELDS,
                error,
            };
            Status::Linking(Step::Fill { form, is_sending })
        };
        let answers = |name: &str| [name.to_string(), String::new()];
        let mut st = state();
        assert!(!st.submit_login(&answers("ana")), "nothing was asked");

        let refused = Some(TextKey::LoginRefused);
        st.ask(
            Request::Fill(Form {
                fields: FIELDS,
                error: refused,
            }),
            0,
        );
        assert_eq!(st.status, filling(refused, false));
        assert!(!st.submit_login(&answers(" ")));
        assert_eq!(
            st.status,
            filling(Some(TextKey::LoginIncomplete), false),
            "the name is missing"
        );
        assert!(st.submit_login(&answers("ana")), "the password is optional");
        assert_eq!(st.status, filling(None, true));
        assert!(!st.submit_login(&answers("ana")), "it is on its way");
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
