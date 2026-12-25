use super::*;
use crate::domain::MediaKind;
use crate::testing::{ANA, FakeChannel, GROUP, ME, MY_ALIAS, context, message, mine};

fn received(cx: &Context, chat: &str, id: &str, text: &str) {
    let message = Message {
        sender_id: Some(ANA.into()),
        text: text.into(),
        ..message(id, 1)
    };
    cx.state().data.push_message(chat, message, true);
}

fn draft(chat: &str, text: &str) -> Draft {
    Draft {
        chat: chat.into(),
        text: text.into(),
        ..Default::default()
    }
}

fn reply(chat: &str, text: &str, to: &str) -> Draft {
    Draft {
        reply_to: Some(to.into()),
        ..draft(chat, text)
    }
}

fn last(cx: &Context, chat: &str) -> Message {
    cx.state().data.chats[chat].messages.last().unwrap().clone()
}

fn photo() -> OutgoingFile {
    OutgoingFile {
        source: None,
        kind: MediaKind::Image,
        mime: "image/jpeg".into(),
        data: vec![1, 2, 3],
        file_name: "photo.jpg".into(),
        width: 10,
        height: 5,
        seconds: 0,
        thumbnail: Some(vec![1]),
        waveform: None,
    }
}

#[tokio::test]
async fn a_sent_text_gets_the_id_of_the_channel() {
    let (cx, channel) = (context(), FakeChannel::default());
    send_text(&cx, &channel, &draft(ANA, "hello"), true).await;
    let m = last(&cx, ANA);
    assert_eq!(
        (m.id.as_str(), m.text.as_str(), m.from_me),
        ("sent-1", "hello", true)
    );
    assert_eq!(channel.calls(), ["text hello"]);
}

#[tokio::test]
async fn a_text_that_fails_stays_in_the_chat_with_the_reason() {
    let (cx, channel) = (context(), FakeChannel::offline());
    send_text(&cx, &channel, &draft(ANA, "hello"), true).await;
    let m = last(&cx, ANA);
    assert!(!m.is_sent());
    assert_eq!(m.text, "hello\n⚠ Not sent: offline");
}

#[tokio::test]
async fn the_time_of_a_sent_text_does_not_depend_on_the_clock() {
    for clock_error in [360, -360] {
        let (cx, channel) = (context(), FakeChannel::default());
        // What this computer would call "now", if its clock were wrong.
        let real = chrono::Utc::now().timestamp() - clock_error;
        send_text(&cx, &channel, &draft(ANA, "question"), true).await;
        {
            let mut st = cx.state();
            st.clock.set(real);
            st.confirm_time("sent-1", real);
        }
        assert_eq!(last(&cx, ANA).ts, real);
        // The next one is right even before it is confirmed.
        send_text(&cx, &channel, &draft(ANA, "more"), true).await;
        let m = last(&cx, ANA);
        assert_eq!(m.text, "more");
        assert!((m.ts - real).abs() <= 1);
    }
}

#[tokio::test]
async fn a_time_confirmed_before_the_id_is_known_is_used() {
    let (cx, channel) = (context(), FakeChannel::default());
    cx.state().confirm_time("sent-1", 100);
    send_text(&cx, &channel, &draft(ANA, "hello"), true).await;
    assert_eq!(last(&cx, ANA).ts, 100);
}

#[tokio::test]
async fn a_link_goes_out_with_its_card_unless_it_was_closed() {
    let (cx, channel) = (context(), FakeChannel::default());
    send_text(&cx, &channel, &draft(ANA, "see https://example.com"), true).await;
    assert_eq!(last(&cx, ANA).link.unwrap().title, "Title");
    send_text(&cx, &channel, &draft(ANA, "see https://example.com"), false).await;
    assert!(last(&cx, ANA).link.is_none());
    assert_eq!(
        channel.calls(),
        [
            "text see https://example.com + card",
            "text see https://example.com"
        ]
    );
}

#[tokio::test]
async fn a_reply_quotes_the_original_message() {
    let (cx, channel) = (context(), FakeChannel::default());
    received(&cx, GROUP, "q", "question");
    send_text(&cx, &channel, &reply(GROUP, "answer", "q"), true).await;
    let quote = last(&cx, GROUP).quote.unwrap();
    assert_eq!((quote.id.as_str(), quote.text.as_str()), ("q", "question"));
    assert_eq!(channel.calls(), [format!("text answer > q of {ANA}")]);
}

#[tokio::test]
async fn our_own_messages_are_quoted_with_our_number() {
    let (cx, channel) = (context(), FakeChannel::default());
    cx.state().data.people.me = vec![ME.into(), MY_ALIAS.into()];
    send_text(&cx, &channel, &draft(ANA, "one"), true).await;
    send_text(&cx, &channel, &reply(ANA, "two", "sent-1"), true).await;
    assert_eq!(channel.calls()[1], format!("text two > sent-1 of {ME}"));
}

#[test]
fn messages_not_sent_yet_or_deleted_cannot_be_quoted() {
    let cx = context();
    received(&cx, ANA, "local-1", "x");
    received(&cx, ANA, "b", "y");
    let mut st = cx.state();
    st.data.apply_deletion(ANA, "b");
    assert!(reply_context(&st, ANA, "local-1").is_none());
    assert!(reply_context(&st, ANA, "b").is_none());
    assert!(reply_context(&st, ANA, "unknown").is_none());
}

#[tokio::test]
async fn a_sent_photo_keeps_a_local_copy() {
    let (cx, channel) = (context(), FakeChannel::default());
    send_file(&cx, &channel, &photo(), &draft(ANA, "caption")).await;
    let m = last(&cx, ANA);
    let media = m.media.unwrap();
    assert_eq!((m.id.as_str(), m.text.as_str()), ("sent-1", "caption"));
    assert_eq!(media.source, "uploaded");
    assert!(media.local.is_some() && media.thumb.is_some());
    assert!(!cx.state().transfers.is_in_progress(&m.id));
}

#[tokio::test]
async fn an_edit_that_fails_is_undone() {
    let cx = context();
    received(&cx, ANA, "a", "old");
    edit(&cx, &FakeChannel::offline(), "a", &draft(ANA, "new")).await;
    let m = last(&cx, ANA);
    assert_eq!((m.text.as_str(), m.edited), ("old", false));
    assert!(cx.state().toast.is_some());

    edit(&cx, &FakeChannel::default(), "a", &draft(ANA, "new")).await;
    let m = last(&cx, ANA);
    assert_eq!((m.text.as_str(), m.edited), ("new", true));
}

#[tokio::test]
async fn a_message_is_deleted_for_everyone_only_if_the_channel_agrees() {
    let cx = context();
    received(&cx, ANA, "a", "text");
    delete_for_everyone(&cx, &FakeChannel::offline(), ANA, "a").await;
    assert!(!last(&cx, ANA).deleted);
    delete_for_everyone(&cx, &FakeChannel::default(), ANA, "a").await;
    assert!(last(&cx, ANA).deleted);
}

#[tokio::test]
async fn deleting_for_me_is_told_only_if_the_message_was_sent() {
    let (cx, channel) = (context(), FakeChannel::default());
    for id in [Message::temporary_id(1), "sent".into()] {
        cx.state().data.push_message(ANA, mine(&id, 1), false);
        let message = last(&cx, ANA);
        let message = reference(&cx.state(), ANA, &message);
        delete_for_me(&cx, &channel, &message).await;
        assert!(cx.state().data.message(ANA, &id).is_none());
    }
    assert_eq!(channel.calls(), ["delete for me sent"]);
}

#[test]
fn only_what_others_say_in_a_group_needs_its_author() {
    let cx = context();
    received(&cx, GROUP, "a", "hi");
    received(&cx, ANA, "a", "hi");
    let st = cx.state();
    let sender = |chat| reference(&st, chat, st.data.message(chat, "a").unwrap()).sender;
    assert_eq!(sender(GROUP).as_deref(), Some(ANA));
    assert_eq!(sender(ANA), None);
}
