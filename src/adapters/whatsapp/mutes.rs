//! The muted chats. WhatsApp sends each change once, so a device linked before Xat stored them
//! has to ask for all of them again.

use super::ids::id;
use crate::application::commands::Context;
use crate::application::incoming::Incoming;
use crate::domain::Mute;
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
pub async fn fetch(cx: Context, client: Arc<Client>) {
    if cx.has_all_mutes() {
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
        Ok(settings) if settings.version > 0 => cx.receive(vec![Incoming::AllMutes]),
        Ok(_) => log::warn!("the muted chats did not arrive; asking again on the next connection"),
        Err(e) => log::warn!("could not check the muted chats: {e}"),
    }
}

pub fn muted(update: &MuteUpdate) -> Incoming {
    let until = match (update.action.muted, update.action.mute_end_timestamp) {
        (Some(true), Some(ms)) if ms > 0 => ms / 1000,
        (Some(true), _) => Mute::FOREVER,
        _ => Mute::OFF,
    };
    let changed = update.timestamp.timestamp_millis();
    Incoming::Muted {
        chat: id(&update.jid),
        mute: Mute { until, changed },
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/adapters/whatsapp/mutes.rs"]
mod tests;
