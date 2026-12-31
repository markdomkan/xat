//! The connection of an account that is logged in: it goes on until the user logs out, and starts
//! again whenever it drops.

use super::server::{Delivery, Event, Failure, Request, Server, Socket};
use super::session::Session;
use super::{Order, Outgoing};
use crate::application::commands::Context;
use crate::application::connection::ConnectionEvent;
use crate::application::incoming::{Arrival, Incoming};
use crate::application::ports::ChannelError;
use crate::domain::Message;
use futures_util::{SinkExt, StreamExt};
use std::time::Duration;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::MissedTickBehavior;
use tokio_websockets::Message as Frame;

/// If nothing arrives between two of them, the connection is lost.
const PING_EVERY: Duration = Duration::from_secs(30);
/// The server closes with this code when the session is over.
const SESSION_OVER: u16 = 4001;
/// Before connecting again. It doubles with each failure.
const FIRST_WAIT: Duration = Duration::from_secs(1);
const LONGEST_WAIT: Duration = Duration::from_secs(60);

pub enum End {
    LoggedOut {
        by_user: bool,
    },
    /// Xat is closing.
    Closing,
}

/// Why a connection ended.
enum Break {
    Dropped,
    Ended(End),
}

/// A message on its way: the server has not given it back yet.
struct Pending {
    reference: String,
    message: Outgoing,
}

/// Cancelling can arrive when the user has just got in, and then it is logging out.
///
/// `is_new` if the user has just logged in: what they have from before is not news.
pub async fn keep(
    cx: &Context,
    server: &Server,
    session: &Session,
    is_new: bool,
    orders: &mut UnboundedReceiver<Order>,
) -> End {
    let mut account = Account {
        cx,
        me: &session.name,
        pending: Vec::new(),
        is_old: is_new,
        is_ready: false,
    };
    let mut wait = FIRST_WAIT;
    loop {
        let connecting = server.connect(&session.token, newest(cx));
        let ended = match while_offline(orders, connecting).await {
            Ok(Ok(socket)) => {
                wait = FIRST_WAIT;
                account.talk(socket, orders).await
            }
            Ok(Err(Failure::LoggedOut)) => Break::Ended(End::LoggedOut { by_user: false }),
            Ok(Err(_)) => Break::Dropped,
            Err(end) => Break::Ended(end),
        };
        if let Break::Ended(end) = ended {
            return end;
        }
        cx.receive(vec![ConnectionEvent::Disconnected { reason: None }.into()]);
        if let Err(end) = while_offline(orders, tokio::time::sleep(wait)).await {
            return end;
        }
        wait = (wait * 2).min(LONGEST_WAIT);
    }
}

/// The number of the last message that Xat has: its id.
fn newest(cx: &Context) -> u64 {
    let st = cx.state();
    let messages = st.data.chats.values().flat_map(|c| &c.messages);
    messages
        .filter_map(|m| m.id.parse().ok())
        .max()
        .unwrap_or(0)
}

/// Waits for `work`, unless the account ends first. Meanwhile nothing can be sent.
async fn while_offline<T>(
    orders: &mut UnboundedReceiver<Order>,
    work: impl Future<Output = T>,
) -> Result<T, End> {
    tokio::pin!(work);
    loop {
        let order = tokio::select! {
            done = &mut work => return Ok(done),
            order = orders.recv() => order,
        };
        match order {
            None => return Err(End::Closing),
            Some(Order::LogOut | Order::Cancel) => return Err(End::LoggedOut { by_user: true }),
            Some(Order::Send(message)) => refuse(message, "not connected"),
            // The user is already in.
            Some(Order::Start | Order::Submit(_)) => {}
        }
    }
}

fn refuse(message: Outgoing, why: &str) {
    let _ = message.sent.send(Err(ChannelError(why.into())));
}

struct Account<'a> {
    cx: &'a Context,
    me: &'a str,
    pending: Vec<Pending>,
    /// What arrives is from before the user logged in on this computer.
    is_old: bool,
    /// What was sent while Xat was not connected has already arrived.
    is_ready: bool,
}

impl Account<'_> {
    async fn talk(&mut self, mut socket: Socket, orders: &mut UnboundedReceiver<Order>) -> Break {
        self.is_ready = false;
        let me = vec![self.me.to_string()];
        self.cx
            .receive(vec![ConnectionEvent::Connected { me }.into()]);
        let mut ping = tokio::time::interval(PING_EVERY);
        ping.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut is_silent = false;
        loop {
            let step = tokio::select! {
                order = orders.recv() => self.obey(&mut socket, order).await,
                frame = socket.next() => {
                    is_silent = false;
                    self.read(&mut socket, frame).await
                }
                _ = ping.tick() => {
                    if std::mem::replace(&mut is_silent, true) {
                        Err(Break::Dropped)
                    } else {
                        write(&mut socket, "ping".into()).await
                    }
                }
            };
            if let Err(ended) = step {
                return ended;
            }
        }
    }

    async fn obey(&mut self, socket: &mut Socket, order: Option<Order>) -> Result<(), Break> {
        match order {
            None => Err(Break::Ended(End::Closing)),
            Some(Order::LogOut | Order::Cancel) => {
                Err(Break::Ended(End::LoggedOut { by_user: true }))
            }
            Some(Order::Send(message)) => {
                let reference = new_reference();
                self.pending.push(Pending { reference, message });
                // The others wait for what arrived meanwhile, which may have them.
                let last = self.pending.len() - 1;
                if self.is_ready {
                    self.send_from(socket, last).await?;
                }
                Ok(())
            }
            // The user is already in.
            Some(Order::Start | Order::Submit(_)) => Ok(()),
        }
    }

    async fn read(
        &mut self,
        socket: &mut Socket,
        frame: Option<Result<Frame, tokio_websockets::Error>>,
    ) -> Result<(), Break> {
        let Some(Ok(frame)) = frame else {
            return Err(Break::Dropped);
        };
        if let Some((code, _)) = frame.as_close() {
            return Err(if u16::from(code) == SESSION_OVER {
                Break::Ended(End::LoggedOut { by_user: false })
            } else {
                Break::Dropped
            });
        }
        // Whatever else arrives, such as `pong`, only says that the connection is alive.
        let event = frame.as_text().and_then(|t| serde_json::from_str(t).ok());
        match event {
            Some(Event::Message(delivery)) => self.deliver(delivery),
            Some(Event::Ready) => {
                self.is_ready = true;
                self.is_old = false;
                self.cx.receive(vec![ConnectionEvent::UpToDate.into()]);
                self.send_from(socket, 0).await?;
            }
            Some(Event::Error { code, reference }) => {
                if let Some(message) = self.settle(reference.as_deref()) {
                    refuse(message, reason(&code));
                }
            }
            None => {}
        }
        Ok(())
    }

    /// Sends what is pending, from the one at `first`.
    async fn send_from(&self, socket: &mut Socket, first: usize) -> Result<(), Break> {
        for Pending { reference, message } in &self.pending[first..] {
            let request = Request::Send {
                to: &message.to,
                text: &message.text,
                reference,
            };
            let request = serde_json::to_string(&request).expect("texts are always valid JSON");
            write(socket, request).await?;
        }
        Ok(())
    }

    fn deliver(&mut self, delivery: Delivery) {
        let id = delivery.seq.to_string();
        if let Some(message) = self.settle(delivery.reference.as_deref()) {
            self.cx.receive(vec![Incoming::Delivered {
                id: id.clone(),
                ts: delivery.at,
            }]);
            let _ = message.sent.send(Ok(id));
            return;
        }
        let from_me = delivery.from == self.me;
        let message = Message {
            id,
            from_me,
            sender_id: Some(delivery.from.clone()),
            text: delivery.text,
            ts: delivery.at,
            ..Default::default()
        };
        let chat = if from_me { delivery.to } else { delivery.from };
        self.cx.receive(vec![if self.is_old {
            Incoming::OldMessage { chat, message }
        } else {
            Incoming::Message(Arrival {
                chat,
                message,
                late: !self.is_ready,
            })
        }]);
    }

    /// The message that has this reference is not pending any more.
    fn settle(&mut self, reference: Option<&str>) -> Option<Outgoing> {
        let index = self
            .pending
            .iter()
            .position(|p| Some(p.reference.as_str()) == reference)?;
        Some(self.pending.remove(index).message)
    }
}

async fn write(socket: &mut Socket, text: String) -> Result<(), Break> {
    let sent = socket.send(Frame::text(text)).await;
    sent.map_err(|_| Break::Dropped)
}

fn new_reference() -> String {
    let now = chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default();
    format!("{now:x}")
}

/// It is saved with the message, in English like the other notices.
fn reason(code: &str) -> &'static str {
    match code {
        "unknown_user" => "nobody has that name",
        "invalid_text" => "the text is too long",
        _ => "the server refused it",
    }
}
