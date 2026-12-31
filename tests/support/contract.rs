//! What every channel has to do, whichever features it has. The tests of each channel run this
//! against a test service: it needs a connected channel that sends its events to `cx`, and a chat
//! that has a message and where someone answers.

use crate::application::commands::{Command, Context, Draft, run};
use crate::application::login::Step;
use crate::application::messages::reference;
use crate::application::ports::{Channel, OutgoingFile, OutgoingText};
use crate::application::{Avatar, Status, reactions};
use crate::domain::{Chat, Media, MediaKind, Message};
use std::time::Duration;

const PATIENCE: Duration = Duration::from_secs(5);

pub async fn check(cx: &Context, channel: &dyn Channel, chat: &str) {
    until(cx, "it connects", |cx| {
        cx.state().status == Status::Connected
    })
    .await;
    sends_and_receives(cx, channel, chat).await;
    edits(cx, channel, chat).await;
    reacts(cx, channel, chat).await;
    asks_for_history(cx, channel, chat).await;
    reads(cx, channel, chat).await;
    tells_who_is_online(cx, channel, chat).await;
    gets_pictures(cx, channel, chat).await;
    sends_files(channel, chat).await;
    // The last one, because it leaves nothing to work with.
    deletes(cx, channel, chat).await;
    assert_eq!(cx.state().toast, None);
}

/// Out of the account and in again, until the channel asks the user for something. The channel has
/// to be connected, and ends without an account.
pub async fn check_login(cx: &Context, channel: &dyn Channel) {
    until(cx, "it connects", |cx| {
        cx.state().status == Status::Connected
    })
    .await;
    channel.login().log_out();
    let unlinked = |cx: &Context| cx.state().status == Status::Unlinked { by_service: false };
    until(cx, "it logs out", unlinked).await;
    assert!(cx.state().data.chats.is_empty());

    assert!(cx.state().start_linking());
    channel.login().start();
    until(
        cx,
        "it asks the user for something",
        |cx| matches!(&cx.state().status, Status::Linking(step) if *step != Step::Wait),
    )
    .await;
    assert!(cx.state().cancel_linking());
    channel.login().cancel();
    until(cx, "it forgets the login", unlinked).await;
}

/// What the service says can take a moment to arrive.
async fn until(cx: &Context, what: &str, done: impl Fn(&Context) -> bool) {
    let wait = async {
        while !done(cx) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    let arrived = tokio::time::timeout(PATIENCE, wait).await;
    assert!(arrived.is_ok(), "not in time: {what}");
}

fn look<T>(cx: &Context, chat: &str, see: impl Fn(&Chat) -> T) -> T {
    see(&cx.state().data.chats[chat])
}

fn message(cx: &Context, chat: &str, id: &str) -> Option<Message> {
    cx.state().data.message(chat, id).cloned()
}

fn received(chat: &Chat) -> usize {
    chat.messages.iter().filter(|m| !m.from_me).count()
}

/// Sends a text and returns the id that the service gave it.
async fn send(cx: &Context, channel: &dyn Channel, chat: &str, text: &str) -> String {
    let draft = Draft {
        chat: chat.into(),
        text: text.into(),
        ..Default::default()
    };
    let command = Command::Send {
        draft,
        preview: false,
    };
    run(cx, channel, command).await;
    let sent = look(cx, chat, |c| {
        let mine = c
            .messages
            .iter()
            .rev()
            .find(|m| m.from_me && m.text == text);
        mine.cloned()
    });
    let sent = sent.expect("the message is in the chat as it was written");
    assert!(sent.is_sent(), "the service gives the message an id");
    sent.id
}

async fn sends_and_receives(cx: &Context, channel: &dyn Channel, chat: &str) {
    let before = look(cx, chat, received);
    let first = send(cx, channel, chat, "one").await;
    let second = send(cx, channel, chat, "two").await;
    assert_ne!(first, second);
    until(cx, "an answer arrives", |cx| {
        look(cx, chat, received) > before
    })
    .await;
}

async fn edits(cx: &Context, channel: &dyn Channel, chat: &str) {
    let id = send(cx, channel, chat, "before").await;
    let command = Command::Edit {
        id: id.clone(),
        draft: Draft {
            chat: chat.into(),
            text: "after".into(),
            ..Default::default()
        },
    };
    run(cx, channel, command).await;
    let expected = match channel.edits() {
        Some(_) => "after",
        None => "before",
    };
    assert_eq!(message(cx, chat, &id).unwrap().text, expected);
}

async fn reacts(cx: &Context, channel: &dyn Channel, chat: &str) {
    if channel.reactions().is_none() {
        return;
    }
    let id = send(cx, channel, chat, "react to this").await;
    for emoji in ["👍", ""] {
        reactions::toggle(&mut cx.state(), chat, &id, "👍");
        let command = Command::React {
            chat: chat.into(),
            id: id.clone(),
        };
        run(cx, channel, command).await;
        let message = message(cx, chat, &id).unwrap();
        assert_eq!(message.my_reaction().unwrap().emoji, emoji);
        assert!(cx.state().changing_reactions.is_empty());
    }
}

async fn asks_for_history(cx: &Context, channel: &dyn Channel, chat: &str) {
    let (count, unread) = look(cx, chat, |c| (c.messages.len(), c.unread));
    let first = {
        let st = cx.state();
        reference(&st, chat, &st.data.chats[chat].messages[0])
    };
    let command = Command::FetchHistory {
        before: first.clone(),
        count: 3,
    };
    run(cx, channel, command).await;
    if channel.history().is_none() {
        return assert_eq!(look(cx, chat, |c| c.messages.len()), count);
    }
    until(cx, "older messages arrive", |cx| {
        look(cx, chat, |c| c.messages[0].ts < first.ts)
    })
    .await;
    assert_eq!(look(cx, chat, |c| c.unread), unread, "they are not new");
}

async fn reads(cx: &Context, channel: &dyn Channel, chat: &str) {
    let messages = {
        let mut st = cx.state();
        st.set_foreground(true);
        st.read_chat(chat)
    };
    let messages = messages.expect("the answers are unread");
    let command = Command::MarkRead {
        chat: chat.into(),
        messages,
    };
    run(cx, channel, command).await;
    if channel.read_receipts().is_some() {
        let unsent = &cx.state().data.unsent_reads;
        assert!(unsent.is_empty(), "the service knows what was read");
    }
}

/// Whether someone is online depends on them, so it is enough that the service can be asked.
async fn tells_who_is_online(cx: &Context, channel: &dyn Channel, chat: &str) {
    if let Some(presence) = channel.presence() {
        presence.set_online(true).await.unwrap();
        if !cx.state().data.is_group(chat) {
            presence.set_following(chat, true).await.unwrap();
            presence.set_following(chat, false).await.unwrap();
        }
        presence.set_online(false).await.unwrap();
    }
}

async fn gets_pictures(cx: &Context, channel: &dyn Channel, chat: &str) {
    run(cx, channel, Command::FetchPicture { id: chat.into() }).await;
    let picture = cx.state().avatars.get(chat).cloned();
    match channel.pictures() {
        Some(_) => assert!(matches!(picture, Some(Avatar::Path(_) | Avatar::None))),
        None => assert_eq!(picture, None),
    }
}

async fn sends_files(channel: &dyn Channel, chat: &str) {
    let Some(attachments) = channel.attachments() else {
        return;
    };
    let file = OutgoingFile {
        source: None,
        kind: MediaKind::Document,
        mime: "text/plain".into(),
        data: b"some notes".to_vec(),
        file_name: "notes.txt".into(),
        width: 0,
        height: 0,
        seconds: 0,
        thumbnail: None,
        waveform: None,
    };
    let caption = OutgoingText {
        chat,
        text: "",
        mentions: &[],
        reply_to: None,
    };
    let sent = attachments.send_media(&file, &caption).await.unwrap();
    let media = Media {
        source: sent.source,
        ..file.media()
    };
    assert_eq!(attachments.download(&media).await.unwrap(), file.data);
}

async fn deletes(cx: &Context, channel: &dyn Channel, chat: &str) {
    let everyone = send(cx, channel, chat, "delete for everyone").await;
    let me = send(cx, channel, chat, "delete for me").await;
    let mine = message(cx, chat, &me).unwrap();
    let mine = reference(&cx.state(), chat, &mine);
    let command = Command::DeleteForEveryone {
        chat: chat.into(),
        id: everyone.clone(),
    };
    run(cx, channel, command).await;
    run(cx, channel, Command::DeleteForMe { message: mine }).await;
    let can = channel.deletions().is_some();
    assert_eq!(message(cx, chat, &everyone).unwrap().deleted, can);
    assert_eq!(message(cx, chat, &me).is_none(), can);
}
