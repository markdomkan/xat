//! Its two ways in: a code that is scanned by itself, and a form that takes any password but one.

use super::{NAME, Simulated};
use crate::application::connection::ConnectionEvent;
use crate::application::login::{Field, Form, Request};
use crate::application::ports::Login;
use crate::texts::TextKey;
use std::time::Duration;

/// How long its code is on screen, as if someone scanned it then.
const SCANNED_AFTER: Duration = Duration::from_secs(3);
/// How long it looks at the answers of its form.
const CHECKED_AFTER: Duration = Duration::from_secs(1);
/// Any other password is right.
const WRONG_PASSWORD: &str = "wrong";
const FIELDS: &[Field] = &[
    Field {
        label: TextKey::LoginName,
        is_secret: false,
        is_optional: false,
    },
    Field {
        label: TextKey::LoginPassword,
        is_secret: true,
        is_optional: false,
    },
];

/// How the user logs in.
#[derive(Clone, Copy)]
pub enum WayIn {
    Code,
    Form,
}

impl Simulated {
    /// Shows a code and links the account by itself.
    async fn pair(self) {
        let code = ConnectionEvent::Asks(Request::Scan {
            code: NAME.into(),
            lasts: SCANNED_AFTER,
        });
        self.cx.receive(vec![code.into()]);
        tokio::time::sleep(SCANNED_AFTER).await;
        self.enter();
    }

    fn ask_password(&self, error: Option<TextKey>) {
        let form = Form {
            fields: FIELDS,
            error,
        };
        self.cx
            .receive(vec![ConnectionEvent::Asks(Request::Fill(form)).into()]);
    }

    async fn check(self, answers: Vec<String>) {
        tokio::time::sleep(CHECKED_AFTER).await;
        if answers.last().is_some_and(|a| a == WRONG_PASSWORD) {
            self.ask_password(Some(TextKey::LoginRefused));
        } else {
            self.enter();
        }
    }

    /// Until the user cancels.
    fn keep_entering(&self, how: impl Future<Output = ()> + Send + 'static) {
        let task = tokio::spawn(how);
        *self.entering.lock().unwrap() = Some(task.abort_handle());
    }

    fn leave(&self) {
        let unlinked = ConnectionEvent::Unlinked { by_service: false };
        self.cx.receive(vec![unlinked.into()]);
    }
}

impl Login for Simulated {
    fn start(&self) {
        match self.way_in {
            WayIn::Code => self.keep_entering(self.clone().pair()),
            WayIn::Form => self.ask_password(None),
        }
    }

    fn submit(&self, answers: Vec<String>) {
        self.keep_entering(self.clone().check(answers));
    }

    fn cancel(&self) {
        if let Some(entering) = self.entering.lock().unwrap().take() {
            entering.abort();
        }
        self.leave();
    }

    fn log_out(&self) {
        self.cx.receive(vec![ConnectionEvent::LoggedOut.into()]);
        self.leave();
    }
}

#[cfg(test)]
mod tests {
    use super::super::SimulatedIds;
    use super::*;
    use crate::application::Status;
    use crate::application::login::Step;
    use crate::testing::{context, contract};
    use std::collections::HashSet;

    #[tokio::test]
    async fn keeps_the_contract_of_the_login() {
        for way_in in [WayIn::Code, WayIn::Form] {
            let cx = context();
            cx.state().data.ids = &SimulatedIds;
            let channel = Simulated::connect(cx.clone(), HashSet::new(), way_in);
            contract::check_login(&cx, &channel).await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_wrong_password_is_asked_again() {
        let cx = context();
        let channel = Simulated::connect(cx.clone(), HashSet::new(), WayIn::Form);
        channel.log_out();
        cx.state().start_linking();
        channel.start();
        for (password, error) in [
            (WRONG_PASSWORD, Some(TextKey::LoginRefused)),
            ("right", None),
        ] {
            let answers = vec!["ana".to_string(), password.to_string()];
            assert!(cx.state().submit_login(&answers));
            channel.submit(answers);
            tokio::time::sleep(CHECKED_AFTER * 2).await;
            let asked = match &cx.state().status {
                Status::Linking(Step::Fill { form, .. }) => form.error,
                _ => None,
            };
            assert_eq!(asked, error);
        }
        assert_eq!(cx.state().status, Status::Connected);
    }
}
