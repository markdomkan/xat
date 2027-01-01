//! A server of our own chat with a single account, "me", and someone who answers: "ana".

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio_websockets::{CloseCode, Message, ServerBuilder, WebSocketStream};

pub const PASSWORD: &str = "a good password";
/// As if it had been tried too many times.
pub const TOO_MANY: &str = "once too many";
pub const TOKEN: &str = "token";
/// It takes the message and drops the connection before giving it back.
pub const DROPS: &str = "drop the connection";
/// It ends the session.
pub const ENDS: &str = "end the session";

#[derive(Clone, Default)]
pub struct ChatServer(Arc<Mutex<Vec<Value>>>);

impl ChatServer {
    /// Returns its address. It starts with a message from Ana.
    pub async fn start() -> String {
        let server = Self::default();
        server.add("ana", "me", "Hello!", &Value::Null);
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(server.clone().attend(stream));
            }
        });
        address
    }

    fn add(&self, from: &str, to: &str, text: &str, reference: &Value) -> Value {
        let mut messages = self.0.lock().unwrap();
        let mut message = json!({
            "type": "message", "seq": messages.len() + 1, "from": from, "to": to, "text": text, "at": 1000,
        });
        if !reference.is_null() {
            message["reference"] = reference.clone();
        }
        messages.push(message.clone());
        message
    }

    async fn attend(self, stream: TcpStream) {
        let mut start = [0; 3];
        stream.peek(&mut start).await.unwrap();
        if &start == b"GET" {
            let (request, socket) = ServerBuilder::new().accept(stream).await.unwrap();
            let after = request.uri().query().unwrap().replace("after=", "");
            self.talk(socket, after.parse().unwrap()).await;
        } else {
            answer(stream).await;
        }
    }

    async fn talk(&self, mut socket: WebSocketStream<TcpStream>, after: usize) {
        let mut waiting = self.0.lock().unwrap()[after..].to_vec();
        waiting.push(json!({ "type": "ready" }));
        for event in waiting {
            say(&mut socket, &event).await;
        }
        while let Some(Ok(frame)) = socket.next().await {
            let Some(sent) = frame
                .as_text()
                .and_then(|t| serde_json::from_str::<Value>(t).ok())
            else {
                continue;
            };
            let text = sent["text"].as_str().unwrap();
            if text == ENDS {
                let close = Message::close(CloseCode::try_from(4001).ok(), "");
                let _ = socket.send(close).await;
                return;
            }
            if sent["to"] != "ana" {
                let refusal = json!({ "type": "error", "code": "unknown_user", "reference": sent["reference"] });
                say(&mut socket, &refusal).await;
                continue;
            }
            let given_back = self.add("me", "ana", text, &sent["reference"]);
            if text == DROPS {
                return;
            }
            say(&mut socket, &given_back).await;
            let reply = self.add("ana", "me", &format!("You said: {text}"), &Value::Null);
            say(&mut socket, &reply).await;
        }
    }
}

async fn say(socket: &mut WebSocketStream<TcpStream>, event: &Value) {
    let _ = socket.send(Message::text(event.to_string())).await;
}

/// The requests about accounts.
async fn answer(stream: TcpStream) {
    let mut stream = BufReader::new(stream);
    let mut first = String::new();
    stream.read_line(&mut first).await.unwrap();
    let mut length = 0;
    loop {
        let mut header = String::new();
        stream.read_line(&mut header).await.unwrap();
        let header = header.trim().to_lowercase();
        if header.is_empty() {
            break;
        }
        if let Some(value) = header.strip_prefix("content-length:") {
            length = value.trim().parse().unwrap();
        }
    }
    let mut body = vec![0; length];
    stream.read_exact(&mut body).await.unwrap();
    let body: Value = serde_json::from_slice(&body).unwrap_or_default();
    let (status, body) = if first.starts_with("DELETE") {
        ("204 No Content", String::new())
    } else if body["password"] == TOO_MANY {
        (
            "429 Too Many Requests",
            json!({ "code": "too_many_attempts" }).to_string(),
        )
    } else if body["name"] == "me" && body["password"] == PASSWORD {
        ("200 OK", json!({ "token": TOKEN }).to_string())
    } else {
        (
            "401 Unauthorized",
            json!({ "code": "wrong_credentials" }).to_string(),
        )
    };
    let length = body.len();
    let answer =
        format!("HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}");
    let _ = stream.write_all(answer.as_bytes()).await;
}
