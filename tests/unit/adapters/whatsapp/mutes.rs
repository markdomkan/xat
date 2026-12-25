use super::*;
use whatsapp_rust::wacore::store::in_memory::InMemoryBackend;

const ANA: &str = "34600000001@s.whatsapp.net";

fn update(muted: bool, end: Option<i64>, changed: i64) -> MuteUpdate {
    MuteUpdate::builder()
        .jid(ANA.parse().unwrap())
        .timestamp(chrono::DateTime::from_timestamp_millis(changed).unwrap())
        .action(Box::new(wa::sync_action_value::MuteAction {
            muted: Some(muted),
            mute_end_timestamp: end,
            ..Default::default()
        }))
        .from_full_sync(false)
        .build()
}

#[test]
fn mutes_are_read_with_their_end() {
    let until = |update: MuteUpdate| match muted(&update) {
        Incoming::Muted { chat, mute } if chat == ANA => mute.until,
        other => panic!("not a mute of Ana: {other:?}"),
    };
    assert_eq!(until(update(true, Some(20_000), 1)), 20);
    assert_eq!(until(update(true, Some(-1), 2)), Mute::FOREVER);
    assert_eq!(until(update(false, Some(0), 3)), Mute::OFF);
}

#[tokio::test]
async fn the_settings_are_asked_for_from_the_start() {
    let store = InMemoryBackend::new();
    let known = HashState {
        version: 7,
        ..Default::default()
    };
    store.set_version(SETTINGS.as_str(), known).await.unwrap();
    forget_version(&store).await.unwrap();
    let version = store.get_version(SETTINGS.as_str()).await.unwrap().version;
    assert_eq!(version, 0);
}
