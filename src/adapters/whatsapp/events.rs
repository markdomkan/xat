//! What WhatsApp tells us: connection changes, new messages, names and pictures.

use super::client::Account;
use super::messages::{ingest_history, ingest_live, ingest_undecryptable};
use super::mutes;
use crate::application::commands::{Context, Shared};
use crate::application::{Status, presence};
use crate::domain::strip_device;
use crate::texts::{TextKey, localized};
use std::sync::Arc;
use std::time::Duration;
use whatsapp_rust::prelude::*;

const AFTER_NAME_CHANGE: Duration = Duration::from_secs(2);

fn set_status(state: &Shared, status: Status) {
    state.lock().unwrap().status = status;
}

pub async fn handle(cx: &Context, event: &Event, client: &Arc<Client>) {
    let state = &cx.state;
    match event {
        Event::PairingQrCode(q) => {
            let now = chrono::Utc::now().timestamp();
            state
                .lock()
                .unwrap()
                .show_qr(q.code.clone(), q.timeout, now);
        }
        Event::PairingQrCodesExhausted(_) => set_status(state, Status::QrExpired),
        Event::PairSuccess(_) => set_status(state, Status::Syncing),
        Event::Connected(_) => {
            {
                let mut st = state.lock().unwrap();
                let me: Vec<String> = [client.pn(), client.lid()]
                    .into_iter()
                    .flatten()
                    .map(|j| strip_device(&j.to_string()))
                    .collect();
                if !me.is_empty() && st.data.me != me {
                    st.data.me = me;
                    st.data.dirty = true;
                }
                if st.status != Status::Syncing || !st.data.chats.is_empty() {
                    st.status = Status::Connected;
                }
            }
            let (groups_client, state) = (client.clone(), state.clone());
            tokio::spawn(async move { refresh_groups(&groups_client, &state).await });
            let (mutes_client, state) = (client.clone(), cx.state.clone());
            tokio::spawn(async move { mutes::fetch(&mutes_client, &state).await });
            // The library has just announced us as online, whether Xat is in front or not.
            presence::announce(cx, &Account(client.clone())).await;
        }
        // The library announces us as online right after this too, but it does not say when.
        Event::SelfPushNameUpdated(_) => {
            tokio::time::sleep(AFTER_NAME_CHANGE).await;
            presence::announce(cx, &Account(client.clone())).await;
        }
        Event::OfflineSyncCompleted(_) => set_status(state, Status::Connected),
        Event::Disconnected(_) => {
            let mut st = state.lock().unwrap();
            st.status = Status::Disconnected(localized(TextKey::Reconnecting));
            st.forget_contact_online();
        }
        Event::Presence(p) => {
            let mut st = state.lock().unwrap();
            st.set_contact_online(&p.from.to_string(), !p.unavailable);
        }
        Event::LoggedOut(_) => {
            let mut st = state.lock().unwrap();
            st.clear();
            st.save();
            st.status = Status::LoggedOut;
        }
        Event::Messages(batch) => {
            let mut st = state.lock().unwrap();
            for m in batch.iter() {
                ingest_live(&mut st, &m.message, &m.info);
            }
            if st.status == Status::Syncing {
                st.status = Status::Connected;
            }
        }
        Event::ServerAck(ack) => {
            if let Some(ts) = ack.timestamp.map(|t| t.timestamp()) {
                let mut st = state.lock().unwrap();
                st.set_clock(ts);
                if ack.class.as_deref() == Some("message") && ack.error.is_none() {
                    st.confirm_time(&ack.id, ts);
                }
            }
        }
        Event::UndecryptableMessage(failed) => {
            ingest_undecryptable(&mut state.lock().unwrap(), failed);
        }
        Event::HistorySync(h) => {
            let h = h.clone();
            let bg_state = state.clone();
            // Decoding multi-MB history chunks is CPU work: keep it off the async workers.
            let _ = tokio::task::spawn_blocking(move || {
                if let Some(sync) = h.get() {
                    ingest_history(&mut bg_state.lock().unwrap(), sync);
                }
            })
            .await;
            let mut st = state.lock().unwrap();
            if st.status == Status::Syncing {
                st.status = Status::Connected;
            }
        }
        Event::GroupUpdate(_) => {
            let (client, state) = (client.clone(), state.clone());
            tokio::spawn(async move { refresh_groups(&client, &state).await });
        }
        Event::PictureUpdate(p) => {
            // Force a re-fetch next time the avatar is shown.
            let jid = p.jid.to_string();
            cx.files.forget_picture(&jid);
            state.lock().unwrap().avatars.remove(&jid);
        }
        Event::ContactUpdate(c) => {
            let mut st = state.lock().unwrap();
            let a = &c.action;
            if let (Some(lid), Some(pn)) = (&a.lid_jid, &a.pn_jid) {
                st.data.add_lid_mapping(lid, pn);
            }
            let name = a
                .full_name
                .as_deref()
                .or(a.first_name.as_deref())
                .unwrap_or("");
            st.data.set_name(&c.jid.to_string(), name, true);
        }
        Event::MuteUpdate(update) => mutes::apply(&mut state.lock().unwrap().data, update),
        Event::PushNameUpdate(p) => {
            state
                .lock()
                .unwrap()
                .data
                .set_name(&p.jid.to_string(), &p.new_push_name, false);
        }
        _ => {}
    }
}

/// Load all group names and participants in one request.
async fn refresh_groups(client: &Client, state: &Shared) {
    match client.groups().get_participating().await {
        Ok(groups) => {
            let mut st = state.lock().unwrap();
            for (jid, meta) in groups {
                let mut members = Vec::new();
                for p in &meta.participants {
                    let member = strip_device(&p.jid.to_string());
                    // Messages and contacts may know them by number, the group by LID.
                    if let Some(pn) = &p.phone_number
                        && st.data.canonical(&member) == member
                    {
                        st.data.add_lid_mapping(&member, &pn.to_string());
                    }
                    members.push(member);
                }
                st.members.insert(jid.to_string(), members);
                if !meta.subject.is_empty() {
                    let chat = st.data.chat_mut(&jid.to_string());
                    chat.name = Some(meta.subject.clone());
                }
            }
        }
        Err(e) => log::warn!("fetching groups failed: {e}"),
    }
}
