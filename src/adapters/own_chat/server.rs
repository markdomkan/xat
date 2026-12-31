//! The requests to the server, and the messages of its socket.

use serde::{Deserialize, Serialize};
use serde_json::json;
use std::time::Duration;
use tokio::net::TcpStream;
use tokio_websockets::upgrade::Error as UpgradeError;
use tokio_websockets::{ClientBuilder, Error, MaybeTlsStream, WebSocketStream};
use ureq::http::{HeaderValue, StatusCode, header::AUTHORIZATION};
use ureq::{Agent, Body, http::Response};

const TIMEOUT: Duration = Duration::from_secs(10);

pub type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// What the app sends by the socket.
#[derive(Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Request<'a> {
    Send {
        to: &'a str,
        text: &'a str,
        /// Chosen by the app, different for each message. The same one is not sent twice.
        reference: &'a str,
    },
}

/// What arrives by the socket.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Event {
    Message(Delivery),
    /// Everything from before has arrived.
    Ready,
    Error {
        code: String,
        reference: Option<String>,
    },
}

#[derive(Deserialize)]
pub struct Delivery {
    /// Each message has a higher one than those before.
    pub seq: u64,
    pub from: String,
    pub to: String,
    pub text: String,
    /// Unix time, in seconds.
    pub at: i64,
    /// Only in the messages of the user.
    pub reference: Option<String>,
}

#[derive(Debug, PartialEq)]
pub enum Failure {
    /// With one of the codes of `server/src/domain/rejection.ts`.
    Refused(String),
    /// The session is over.
    LoggedOut,
    Unreachable,
}

#[derive(Deserialize)]
struct Granted {
    token: String,
}

#[derive(Deserialize)]
struct Refusal {
    code: String,
}

#[derive(Clone)]
pub struct Server {
    address: String,
    agent: Agent,
}

impl Server {
    /// `address` as `https://example.com`.
    pub fn new(address: String) -> Self {
        let config = Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            .http_status_as_error(false);
        Self {
            address,
            agent: config.build().into(),
        }
    }

    /// Returns the token of a session of the new account.
    pub async fn open_account(
        &self,
        name: &str,
        password: &str,
        invitation: &str,
    ) -> Result<String, Failure> {
        let account = json!({ "name": name, "password": password, "invitation": invitation });
        self.ask_token("accounts", account).await
    }

    /// Returns the token of the session.
    pub async fn open_session(&self, name: &str, password: &str) -> Result<String, Failure> {
        let account = json!({ "name": name, "password": password });
        self.ask_token("sessions", account).await
    }

    /// If the server cannot be told, the session stays there without anyone having its token.
    pub async fn close_session(&self, token: &str) {
        let request = self
            .agent
            .delete(format!("{}/sessions", self.address))
            .header(AUTHORIZATION, bearer(token));
        let _ = in_background(move || request.call()).await;
    }

    /// The messages after number `after` arrive first.
    pub async fn connect(&self, token: &str, after: u64) -> Result<Socket, Failure> {
        // `http` becomes `ws`, and `https` becomes `wss`.
        let address = self.address.replacen("http", "ws", 1);
        let authorization =
            HeaderValue::from_str(&bearer(token)).map_err(|_| Failure::LoggedOut)?;
        let builder = ClientBuilder::new()
            .uri(&format!("{address}/socket?after={after}"))
            .map_err(|_| Failure::Unreachable)?
            .add_header(AUTHORIZATION, authorization)
            .map_err(|_| Failure::Unreachable)?;
        match tokio::time::timeout(TIMEOUT, builder.connect()).await {
            Ok(Ok((socket, _))) => Ok(socket),
            Ok(Err(Error::Upgrade(UpgradeError::DidNotSwitchProtocols(status))))
                if status == StatusCode::UNAUTHORIZED.as_u16() =>
            {
                Err(Failure::LoggedOut)
            }
            _ => Err(Failure::Unreachable),
        }
    }

    async fn ask_token(&self, what: &str, body: serde_json::Value) -> Result<String, Failure> {
        let request = self
            .agent
            .post(format!("{}/{what}", self.address))
            .content_type("application/json");
        let answer = in_background(move || {
            let mut response = request.send(body.to_string())?;
            Ok((response.status(), read(&mut response)?))
        });
        let (status, body) = answer.await.ok_or(Failure::Unreachable)?;
        if status.is_success() {
            let granted: Option<Granted> = serde_json::from_str(&body).ok();
            return granted.map(|g| g.token).ok_or(Failure::Unreachable);
        }
        let refusal: Option<Refusal> = serde_json::from_str(&body).ok();
        Err(refusal.map_or(Failure::Unreachable, |r| Failure::Refused(r.code)))
    }
}

fn bearer(token: &str) -> String {
    format!("Bearer {token}")
}

fn read(response: &mut Response<Body>) -> Result<String, ureq::Error> {
    response.body_mut().read_to_string()
}

/// `None` if there was no answer.
async fn in_background<T: Send + 'static>(
    ask: impl FnOnce() -> Result<T, ureq::Error> + Send + 'static,
) -> Option<T> {
    match tokio::task::spawn_blocking(ask).await.ok()? {
        Ok(answer) => Some(answer),
        Err(e) => {
            log::warn!("the server of our chat: {e}");
            None
        }
    }
}
