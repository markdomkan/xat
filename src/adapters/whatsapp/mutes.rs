//! The muted chats. WhatsApp sends each change once, so a device linked before Xat stored them
//! has to ask for all of them again.

use super::ids::id;
use crate::application::commands::Shared;
use crate::domain::{Chats, Mute};
use std::sync::Arc;
use whatsapp_rust::prelude::*;
use whatsapp_rust::sync_task::MajorSyncTask;
use whatsapp_rust::types::events::MuteUpdate;
use whatsapp_rust::wacore::appstate::hash::HashState;
use whatsapp_rust::wacore::appstate::patch_decode::WAPatchName;
use whatsapp_rust::wacore::store::error::StoreError;
use whatsapp_rust::wacore::store::traits::AppSyncStore;

/// The settings that include the mutes.
const SETTINGS: WAPatchName = WAPatchName::RegularHigh;

/// Forget which version of the settings we have, because the library ignores a complete copy that
/// is not newer. Call it before connecting, when nothing else uses the store.
pub async fn forget_version(store: &impl AppSyncStore) -> Result<(), StoreError> {
    if store.get_version(SETTINGS.as_str()).await?.version > 0 {
        store
            .set_version(SETTINGS.as_str(), HashState::default())
            .await?;
    }
    Ok(())
}

/// Ask for all the settings, unless it was already done. The mutes arrive as events.
pub async fn fetch(client: &Arc<Client>, state: &Shared) {
    if state.lock().unwrap().data.mutes_synced {
        return;
    }
    client
        .process_sync_task(MajorSyncTask::AppStateSync {
            name: SETTINGS,
            full_sync: true,
        })
        .await;
    // The library only logs its errors, but then there is still no version.
    let store = client.persistence_manager().backend();
    match store.get_version(SETTINGS.as_str()).await {
        Ok(settings) if settings.version > 0 => {
            let mut st = state.lock().unwrap();
            st.data.mutes_synced = true;
            st.data.dirty = true;
        }
        Ok(_) => log::warn!("the muted chats did not arrive; asking again on the next connection"),
        Err(e) => log::warn!("could not check the muted chats: {e}"),
    }
}

pub fn apply(chats: &mut Chats, update: &MuteUpdate) {
    let until = match (update.action.muted, update.action.mute_end_timestamp) {
        (Some(true), Some(ms)) if ms > 0 => ms / 1000,
        (Some(true), _) => Mute::FOREVER,
        _ => Mute::OFF,
    };
    let changed = update.timestamp.timestamp_millis();
    chats.set_mute(&id(&update.jid), Mute { until, changed });
}

#[cfg(test)]
mod tests {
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
        let mut chats = Chats::default();
        apply(&mut chats, &update(true, Some(20_000), 1));
        assert!(chats.is_muted(ANA, 19));
        assert!(!chats.is_muted(ANA, 20));
        apply(&mut chats, &update(true, Some(-1), 2));
        assert!(chats.is_muted(ANA, i64::MAX - 1));
        apply(&mut chats, &update(false, Some(0), 3));
        assert!(!chats.is_muted(ANA, 0));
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
}
