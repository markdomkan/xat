//! Logging in with a name and a password. With an invitation, the account is created first.

use super::Order;
use super::server::{Failure, Server};
use super::session::Session;
use crate::application::commands::Context;
use crate::application::connection::ConnectionEvent;
use crate::application::login::{Field, Form, Request};
use crate::texts::TextKey;
use tokio::sync::mpsc::UnboundedReceiver;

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
    Field {
        label: TextKey::LoginInvitation,
        is_secret: false,
        is_optional: true,
    },
];

/// How it ends when the user is asked to log in.
pub enum Outcome {
    In(Session),
    Cancelled,
    /// Xat is closing.
    Closing,
}

pub async fn let_in(
    cx: &Context,
    server: &Server,
    orders: &mut UnboundedReceiver<Order>,
) -> Outcome {
    while let Some(order) = orders.recv().await {
        match order {
            Order::Start => ask(cx, None),
            Order::Cancel => return Outcome::Cancelled,
            Order::Submit(answers) => tokio::select! {
                entered = enter(server, &answers) => match entered {
                    Ok(session) => return Outcome::In(session),
                    Err(error) => ask(cx, Some(error)),
                },
                // Meanwhile, all that the user can do is cancel.
                order = orders.recv() => {
                    return order.map_or(Outcome::Closing, |_| Outcome::Cancelled);
                }
            },
            // There is no account.
            Order::LogOut | Order::Send(_) => {}
        }
    }
    Outcome::Closing
}

fn ask(cx: &Context, error: Option<TextKey>) {
    let form = Form {
        fields: FIELDS,
        error,
    };
    cx.receive(vec![ConnectionEvent::Asks(Request::Fill(form)).into()]);
}

async fn enter(server: &Server, answers: &[String]) -> Result<Session, TextKey> {
    let [name, password, invitation] = answers else {
        return Err(TextKey::LoginIncomplete);
    };
    // All the names are in lower case.
    let (name, invitation) = (name.trim().to_lowercase(), invitation.trim());
    let token = if invitation.is_empty() {
        server.open_session(&name, password).await
    } else {
        server.open_account(&name, password, invitation).await
    };
    match token {
        Ok(token) => Ok(Session { name, token }),
        Err(failure) => Err(reason(&failure)),
    }
}

fn reason(failure: &Failure) -> TextKey {
    let Failure::Refused(code) = failure else {
        return TextKey::LoginUnavailable;
    };
    match code.as_str() {
        "wrong_credentials" => TextKey::LoginRefused,
        "name_taken" => TextKey::LoginNameTaken,
        "wrong_invitation" => TextKey::LoginInvitationWrong,
        "invalid_name" => TextKey::LoginNameInvalid,
        "invalid_password" => TextKey::LoginPasswordShort,
        _ => TextKey::LoginUnavailable,
    }
}
