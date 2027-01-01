//! Our own chat: names, passwords and text between two people. Its server is in `server/`, whose
//! README has the protocol. Only who gets an invitation can have an account.

mod connection;
mod login;
mod server;
mod session;

use self::login::{Outcome, let_in};
use self::server::Server;
use self::session::SessionFile;
use super::storage::{Folder, data_dir};
use crate::application::accounts::Profile;
use crate::application::commands::Context;
use crate::application::connection::ConnectionEvent;
use crate::application::ports::{Channel, ChannelError, Features, LinkCard, Login, OutgoingText};
use crate::domain::Ids;
use crate::texts::TextKey;
use async_trait::async_trait;
use std::ops::RangeInclusive;
use std::sync::Arc;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::oneshot;

pub const NAME: &str = "own-chat";

const ADDRESS: &str = "https://xat.markdomkan.workers.dev";

/// The address of another server, such as `http://localhost:8787`, to try changes.
const ADDRESS_VARIABLE: &str = "XAT_OWN_CHAT";

pub const PROFILE: Profile = Profile {
    name: "Xat",
    color: 0x2F_80_ED,
    summary: TextKey::LogInWithPassword,
    link_title: TextKey::LoginTitle,
    link_steps: &[],
    log_out_warning: TextKey::LogOutWarning,
    log_out_offline: TextKey::LogOutOffline,
};

/// The same rule as in the server.
const NAME_LENGTH: RangeInclusive<usize> = 3..=32;

/// The messages are only text.
pub const FEATURES: Features = Features {
    attachments: false,
    reactions: false,
    new_chats: true,
    edit_window: None,
    deletion_window: None,
};

/// The names are the identifiers.
pub struct OwnChatIds;

impl Ids for OwnChatIds {
    fn written(&self, text: &str) -> Option<String> {
        let name = text.trim().to_lowercase();
        let is_valid = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
        (NAME_LENGTH.contains(&name.len()) && name.chars().all(is_valid)).then_some(name)
    }
}

pub fn folder() -> Folder {
    Folder::new(data_dir().join(NAME))
}

/// What the task that holds the connection is asked for.
enum Order {
    Start,
    Submit(Vec<String>),
    Cancel,
    LogOut,
    Send(Outgoing),
}

struct Outgoing {
    to: String,
    text: String,
    /// With the id of the message.
    sent: oneshot::Sender<Result<String, ChannelError>>,
}

struct OwnChat(UnboundedSender<Order>);

/// Connects if there is a session, or waits for the user to log in.
pub fn connect(cx: Context) -> Arc<dyn Channel> {
    let address = std::env::var(ADDRESS_VARIABLE).unwrap_or_else(|_| ADDRESS.into());
    Arc::new(OwnChat::connect(cx, Server::new(address), folder()))
}

impl OwnChat {
    fn connect(cx: Context, server: Server, folder: Folder) -> Self {
        let (orders_to, orders) = unbounded_channel();
        tokio::spawn(run(cx, server, folder, orders));
        Self(orders_to)
    }

    fn order(&self, order: Order) {
        // Nobody listens only when Xat is closing.
        let _ = self.0.send(order);
    }
}

async fn run(cx: Context, server: Server, folder: Folder, mut orders: UnboundedReceiver<Order>) {
    let file = SessionFile::new(&folder);
    let mut session = file.load();
    let mut by_service = false;
    loop {
        let is_new = session.is_none();
        let current = if let Some(session) = session.take() {
            session
        } else {
            cx.receive(vec![ConnectionEvent::Unlinked { by_service }.into()]);
            match let_in(&cx, &server, &mut orders).await {
                Outcome::In(session) => session,
                Outcome::Cancelled => {
                    by_service = false;
                    continue;
                }
                Outcome::Closing => return,
            }
        };
        if is_new {
            file.save(&current);
            cx.receive(vec![ConnectionEvent::Linked.into()]);
        }
        let connection::End::LoggedOut { by_user } =
            connection::keep(&cx, &server, &current, is_new, &mut orders).await
        else {
            return;
        };
        if by_user {
            server.close_session(&current.token).await;
        }
        cx.receive(vec![ConnectionEvent::LoggedOut.into()]);
        file.delete();
        folder.clear();
        by_service = !by_user;
    }
}

impl Login for OwnChat {
    fn start(&self) {
        self.order(Order::Start);
    }

    fn submit(&self, answers: Vec<String>) {
        self.order(Order::Submit(answers));
    }

    fn cancel(&self) {
        self.order(Order::Cancel);
    }

    fn log_out(&self) {
        self.order(Order::LogOut);
    }
}

#[async_trait]
impl Channel for OwnChat {
    fn login(&self) -> &dyn Login {
        self
    }

    async fn send_text(
        &self,
        text: &OutgoingText<'_>,
        _card: Option<&LinkCard>,
    ) -> Result<String, ChannelError> {
        let (sent, id) = oneshot::channel();
        self.order(Order::Send(Outgoing {
            to: text.chat.into(),
            text: text.text.into(),
            sent,
        }));
        id.await
            .unwrap_or_else(|_| Err(ChannelError("not connected".into())))
    }
}

#[cfg(test)]
mod tests {
    use super::session::Session;
    use super::*;
    use crate::application::Status;
    use crate::application::commands::{Command, Draft, run as run_command};
    use crate::application::login::Step;
    use crate::testing::chat_server::{ChatServer, DROPS, ENDS, PASSWORD, TOKEN, TOO_MANY};
    use crate::testing::{context, contract};
    use std::time::Duration;
    use tempfile::TempDir;

    const ANA: &str = "ana";
    const OUT: Status = Status::Unlinked { by_service: false };

    struct Xat {
        cx: Context,
        channel: OwnChat,
        dir: TempDir,
    }

    impl Xat {
        fn open(address: String, dir: TempDir) -> Self {
            let cx = context();
            cx.state().data.ids = &OwnChatIds;
            let folder = Folder::new(dir.path().into());
            let channel = OwnChat::connect(cx.clone(), Server::new(address), folder);
            Self { cx, channel, dir }
        }

        /// Without a session.
        fn new(address: String) -> Self {
            Self::open(address, tempfile::tempdir().unwrap())
        }

        fn logged_in(address: String) -> Self {
            let dir = tempfile::tempdir().unwrap();
            SessionFile::new(&Folder::new(dir.path().into())).save(&Session {
                name: "me".into(),
                token: TOKEN.into(),
            });
            Self::open(address, dir)
        }

        fn has_session(&self) -> bool {
            self.dir.path().join("session.json").exists()
        }

        async fn until(&self, what: &str, done: impl Fn(&Status) -> bool) {
            let wait = async {
                while !done(&self.cx.state().status) {
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
            };
            let arrived = tokio::time::timeout(Duration::from_secs(5), wait).await;
            assert!(arrived.is_ok(), "{what}: {:?}", self.cx.state().status);
        }

        /// Returns what is wrong with the answers, or `None` if the user is in.
        async fn log_in(&self, answers: [&str; 2]) -> Option<TextKey> {
            let answers = answers.map(String::from).to_vec();
            assert!(self.cx.state().submit_login(&answers));
            self.channel.submit(answers);
            let looks = |s: &Status| {
                matches!(
                    s,
                    Status::Linking(Step::Fill {
                        is_sending: true,
                        ..
                    }) | Status::Syncing
                )
            };
            self.until("it answers", |s| !looks(s)).await;
            match &self.cx.state().status {
                Status::Linking(Step::Fill { form, .. }) => form.error,
                _ => None,
            }
        }

        async fn send(&self, chat: &str, text: &str) {
            let draft = Draft {
                chat: chat.into(),
                text: text.into(),
                ..Default::default()
            };
            let command = Command::Send {
                draft,
                preview: false,
            };
            run_command(&self.cx, &self.channel, command).await;
        }

        fn texts(&self, chat: &str) -> Vec<String> {
            let st = self.cx.state();
            let messages = &st.data.chats[chat].messages;
            messages.iter().map(|m| m.text.clone()).collect()
        }

        async fn start_login(&self) {
            self.until("there is no account", |s| *s == OUT).await;
            assert!(self.cx.state().start_linking());
            self.channel.start();
            self.until("it asks", |s| {
                matches!(s, Status::Linking(Step::Fill { .. }))
            })
            .await;
        }
    }

    #[tokio::test]
    async fn a_chat_starts_with_a_name() {
        let xat = Xat::logged_in(ChatServer::start().await);
        xat.until("it connects", |s| *s == Status::Connected).await;
        let st = xat.cx.state();
        let someone = |text: &str| st.data.someone_new(text);
        assert_eq!(someone(" Joan "), Some("joan".into()));
        for (text, why) in [
            ("jo", "it is too short"),
            ("joan pere", "it has a space"),
            (ANA, "there is a chat with her"),
            ("me", "it is the user"),
        ] {
            assert_eq!(someone(text), None, "{why}");
        }
    }

    #[tokio::test]
    async fn keeps_the_contract() {
        let xat = Xat::logged_in(ChatServer::start().await);
        contract::check(&xat.cx, &xat.channel, ANA).await;
        contract::check_login(&xat.cx, &xat.channel).await;
        assert!(!xat.has_session());
    }

    #[tokio::test]
    async fn the_user_gets_in_with_the_right_password() {
        let xat = Xat::new(ChatServer::start().await);
        xat.start_login().await;
        let wrong = xat.log_in(["me", "wrong"]).await;
        assert_eq!(wrong, Some(TextKey::LoginRefused));
        let too_many = xat.log_in(["me", TOO_MANY]).await;
        assert_eq!(too_many, Some(TextKey::LoginTooManyAttempts));
        assert!(!xat.has_session());
        assert_eq!(xat.log_in([" Me ", PASSWORD]).await, None);
        assert_eq!(xat.cx.state().status, Status::Connected);
        assert!(xat.has_session());
        assert_eq!(xat.texts(ANA), ["Hello!"]);
        assert_eq!(xat.cx.state().data.chats[ANA].unread, 0, "it is not news");
    }

    #[tokio::test]
    async fn cancelling_too_late_logs_out() {
        let xat = Xat::logged_in(ChatServer::start().await);
        xat.until("it connects", |s| *s == Status::Connected).await;
        xat.channel.cancel();
        xat.until("it is out", |s| *s == OUT).await;
        assert!(!xat.has_session());
    }

    #[tokio::test]
    async fn without_a_server_the_user_can_try_again() {
        let xat = Xat::new("http://127.0.0.1:1".into());
        xat.start_login().await;
        let answers = ["me", PASSWORD];
        assert_eq!(xat.log_in(answers).await, Some(TextKey::LoginUnavailable));
    }

    #[tokio::test]
    async fn a_message_survives_a_dropped_connection() {
        let xat = Xat::logged_in(ChatServer::start().await);
        xat.until("it connects", |s| *s == Status::Connected).await;
        xat.send(ANA, DROPS).await;
        assert_eq!(xat.texts(ANA), ["Hello!", DROPS]);
        assert_eq!(xat.cx.state().data.chats[ANA].messages[1].id, "2");
    }

    #[tokio::test]
    async fn a_message_to_nobody_says_so() {
        let xat = Xat::logged_in(ChatServer::start().await);
        xat.until("it connects", |s| *s == Status::Connected).await;
        xat.send("nobody", "hi").await;
        let expected = "hi\n⚠ Not sent: nobody has that name";
        assert_eq!(xat.texts("nobody"), [expected]);
    }

    #[tokio::test]
    async fn the_server_can_end_the_session() {
        let xat = Xat::logged_in(ChatServer::start().await);
        xat.until("it connects", |s| *s == Status::Connected).await;
        xat.send(ANA, ENDS).await;
        xat.until("it is out", |s| *s == Status::Unlinked { by_service: true })
            .await;
        assert!(!xat.has_session());
        assert!(xat.cx.state().data.chats.is_empty());
    }

    /// What the pages of the server do, with the key of `server/.dev.vars.example`.
    fn open_account(address: &str, name: &str) {
        let invited = ureq::post(format!("{address}/invitations"))
            .header("Authorization", "Bearer local-admin-key")
            .send_empty();
        let answer = invited.unwrap().body_mut().read_to_string().unwrap();
        let invitation: serde_json::Value = serde_json::from_str(&answer).unwrap();
        let account = serde_json::json!({
            "name": name, "password": PASSWORD, "invitation": invitation["token"],
        });
        let opened = ureq::post(format!("{address}/accounts")).send(account.to_string());
        assert_eq!(opened.unwrap().status(), 201);
    }

    /// With `bun run dev` in `server/`:
    /// `XAT_OWN_CHAT=http://localhost:8787 cargo test -- --ignored two_people`
    #[tokio::test]
    #[ignore = "it needs the server of our chat"]
    async fn two_people_talk() {
        let address = std::env::var(ADDRESS_VARIABLE).unwrap();
        let unique = chrono::Utc::now().timestamp_millis();
        let names = [format!("joan_{unique}"), format!("pere_{unique}")];
        let people = [(); 2].map(|()| Xat::new(address.clone()));
        for (xat, name) in people.iter().zip(&names) {
            xat.start_login().await;
            let refused = xat.log_in([name, PASSWORD]).await;
            assert_eq!(refused, Some(TextKey::LoginRefused));
            open_account(&address, name);
            assert_eq!(xat.log_in([name, PASSWORD]).await, None);
        }
        let [joan, pere] = &people;
        joan.send(&names[1], "Hello!").await;
        assert_eq!(joan.texts(&names[1]), ["Hello!"]);
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert_eq!(pere.texts(&names[0]), ["Hello!"]);
        joan.channel.log_out();
        joan.until("it is out", |s| *s == OUT).await;
    }
}
