use super::*;
use crate::application::Status;
use crate::testing::{context, contract};

const FEATURES: [&str; 8] = [
    "attachments",
    "edits",
    "deletions",
    "reactions",
    "read_receipts",
    "history",
    "presence",
    "pictures",
];

async fn check(features: &str) {
    let cx = context();
    cx.state().data.ids = &SimulatedIds;
    let channel = Simulated::connect(cx.clone(), parse(features));
    for chat in [ANA, GROUP] {
        contract::check(&cx, &channel, chat).await;
    }
}

#[tokio::test]
async fn keeps_the_contract_with_any_features() {
    check("").await;
    check(&FEATURES.join(",")).await;
    for (i, feature) in FEATURES.iter().enumerate() {
        check(feature).await;
        let mut others = FEATURES.to_vec();
        others.remove(i);
        check(&others.join(",")).await;
    }
}

#[tokio::test]
async fn has_only_the_features_it_is_given() {
    let channel = Simulated::connect(context(), parse("edits, history"));
    assert!(channel.edits().is_some() && channel.history().is_some());
    assert!(channel.reactions().is_none() && channel.attachments().is_none());
}

#[tokio::test]
async fn logging_out_starts_again() {
    let cx = context();
    let channel = Simulated::connect(cx.clone(), HashSet::new());
    let text = OutgoingText {
        chat: ANA,
        text: "hi",
        mentions: &[],
        reply_to: None,
    };
    channel.send_text(&text, None).await.unwrap();
    commands::run(&cx, &channel, Command::LogOut).await;
    let st = cx.state();
    assert_eq!(st.status, Status::Connected);
    assert_eq!(st.data.chats[ANA].messages.len(), 1);
}
