//! WhatsApp connection: runs on its own Tokio runtime thread, translates
//! protocol events into `AppState` updates and executes UI commands.

use crate::domain::{
    LinkPreview, Media, MediaKind, Msg, Quote, is_group, is_masked_number, strip_device,
};
use crate::media::{self, Outgoing};
use crate::preview::{Fetched, Preview};
use crate::reupload::{self, Expired};
use crate::store::{AppState, Avatar, Status, avatar_dir, media_dir, safe_name};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{Semaphore, mpsc};
use whatsapp_rust::UploadOptions;
use whatsapp_rust::prelude::*;

pub type Shared = Arc<Mutex<AppState>>;
/// Called whenever state changed and the UI should redraw.
pub type Notify = Arc<dyn Fn() + Send + Sync>;

pub enum Command {
    /// `reply_to` is the id of the message being answered, if any; `preview` attaches the
    /// preview card of the first link in the text.
    Send {
        chat: String,
        text: String,
        reply_to: Option<String>,
        preview: bool,
    },
    /// Build the preview of a link typed in the composer (already marked as loading).
    FetchPreview {
        link: String,
    },
    SendFile {
        chat: String,
        path: PathBuf,
        caption: String,
        reply_to: Option<String>,
    },
    SendVoice {
        chat: String,
        samples: Vec<f32>,
        rate: u32,
        reply_to: Option<String>,
    },
    Download {
        chat: String,
        id: String,
    },
    FetchAvatar {
        jid: String,
    },
    Edit {
        chat: String,
        id: String,
        text: String,
    },
    DeleteForEveryone {
        chat: String,
        id: String,
    },
    DeleteForMe {
        chat: String,
        id: String,
        from_me: bool,
        sender: Option<String>,
        ts: i64,
    },
    /// Ask the phone to resend `count` messages older than the anchor message.
    FetchHistory {
        chat: String,
        anchor_id: String,
        anchor_from_me: bool,
        anchor_ts: i64,
        count: i32,
    },
    /// (message id, sender jid for group messages)
    MarkRead {
        chat: String,
        ids: Vec<(String, Option<String>)>,
    },
}

pub fn spawn(state: Shared, repaint: Notify) -> mpsc::UnboundedSender<Command> {
    let (tx, rx) = mpsc::unbounded_channel();
    std::thread::Builder::new()
        .name("whatsapp".into())
        .spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .expect("tokio runtime");
            rt.block_on(run(state, repaint, rx));
        })
        .expect("spawn backend thread");
    tx
}

fn set_status(state: &Shared, status: Status) {
    state.lock().unwrap().status = status;
}

fn toast(state: &Shared, text: impl Into<String>) {
    state.lock().unwrap().toast = Some(text.into());
}

async fn run(state: Shared, repaint: Notify, mut rx: mpsc::UnboundedReceiver<Command>) {
    // Periodically flush chats to disk.
    let save_state = state.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(3)).await;
            save_state.lock().unwrap().save();
        }
    });

    // Limits so scrolling a long chat list doesn't fire hundreds of requests at once.
    let avatar_limit = Arc::new(Semaphore::new(4));
    let download_limit = Arc::new(Semaphore::new(3));

    // A session ends when the device is unlinked from the phone: its credentials are
    // dead, so wipe them and start over with a fresh QR code.
    while session(&state, &repaint, &mut rx, &avatar_limit, &download_limit).await {
        wipe_session();
        set_status(&state, Status::Starting);
        repaint();
    }
}

/// The protocol store (device keys, sessions). Chats live separately in chats.json.
fn session_files() -> Vec<PathBuf> {
    let dir = crate::store::data_dir();
    [
        "whatsapp.db",
        "whatsapp.db-wal",
        "whatsapp.db-shm",
        "whatsapp.db-journal",
    ]
    .iter()
    .map(|f| dir.join(f))
    .collect()
}

fn wipe_session() {
    for f in session_files() {
        let _ = std::fs::remove_file(f);
    }
}

/// Runs one linked-device session. Returns true if it ended because the device was
/// logged out (and should restart), false if the UI went away or startup failed.
async fn session(
    state: &Shared,
    repaint: &Notify,
    rx: &mut mpsc::UnboundedReceiver<Command>,
    avatar_limit: &Arc<Semaphore>,
    download_limit: &Arc<Semaphore>,
) -> bool {
    let db = crate::store::data_dir().join("whatsapp.db");
    let backend = match SqliteStore::new(db.to_string_lossy().as_ref()).await {
        Ok(b) => b,
        Err(e) => {
            set_status(state, Status::Disconnected(format!("Database error: {e}")));
            repaint();
            return false;
        }
    };

    let logged_out = Arc::new(tokio::sync::Notify::new());
    let ev_logged_out = logged_out.clone();
    let ev_state = state.clone();
    let ev_repaint = repaint.clone();
    let bot = Bot::builder()
        .with_backend(backend)
        .with_push_name("Xat")
        .on_event(move |event, client| {
            let state = ev_state.clone();
            let repaint = ev_repaint.clone();
            let logged_out = ev_logged_out.clone();
            async move {
                if matches!(*event, Event::LoggedOut(_)) {
                    logged_out.notify_one();
                }
                handle_event(&state, &event, &client).await;
                repaint();
            }
        })
        .build()
        .await;

    let bot = match bot {
        Ok(b) => b,
        Err(e) => {
            set_status(state, Status::Disconnected(format!("Startup error: {e}")));
            repaint();
            return false;
        }
    };
    let handle = bot.spawn();
    let client = handle.client();

    loop {
        let cmd = tokio::select! {
            cmd = rx.recv() => cmd,
            _ = logged_out.notified() => {
                let _ = tokio::time::timeout(Duration::from_secs(5), handle.shutdown()).await;
                return true;
            }
        };
        let Some(cmd) = cmd else { return false };
        let client = client.clone();
        let state = state.clone();
        let repaint = repaint.clone();
        let avatar_limit = avatar_limit.clone();
        let download_limit = download_limit.clone();
        tokio::spawn(async move {
            match cmd {
                Command::Send {
                    chat,
                    text,
                    reply_to,
                    preview,
                } => send_text(&client, &state, &repaint, chat, text, reply_to, preview).await,
                Command::FetchPreview { link } => fetch_preview(&state, link).await,
                Command::SendFile {
                    chat,
                    path,
                    caption,
                    reply_to,
                } => match tokio::task::spawn_blocking(move || media::prepare_file(&path)).await {
                    Ok(Ok(o)) => {
                        send_media(&client, &state, &repaint, chat, o, caption, reply_to).await
                    }
                    Ok(Err(e)) => toast(&state, format!("Could not read file: {e}")),
                    Err(e) => toast(&state, format!("Could not read file: {e}")),
                },
                Command::SendVoice {
                    chat,
                    samples,
                    rate,
                    reply_to,
                } => {
                    match tokio::task::spawn_blocking(move || {
                        crate::audio::encode_voice(&samples, rate)
                    })
                    .await
                    {
                        Ok(Ok((data, seconds, waveform))) => {
                            let o = Outgoing {
                                source: None,
                                kind: MediaKind::Voice,
                                mime: "audio/ogg; codecs=opus".into(),
                                data,
                                file_name: "voice.ogg".into(),
                                width: 0,
                                height: 0,
                                seconds,
                                thumbnail: None,
                                waveform: Some(waveform),
                            };
                            send_media(&client, &state, &repaint, chat, o, String::new(), reply_to)
                                .await
                        }
                        Ok(Err(e)) => toast(&state, format!("Could not encode audio: {e}")),
                        Err(e) => toast(&state, format!("Could not encode audio: {e}")),
                    }
                }
                Command::Download { chat, id } => {
                    download(&client, &state, &repaint, &download_limit, chat, id).await
                }
                Command::FetchAvatar { jid } => {
                    let _permit = avatar_limit.acquire().await;
                    fetch_avatar(&client, &state, jid).await
                }
                Command::MarkRead { chat, ids } => mark_read(&client, chat, ids).await,
                Command::FetchHistory {
                    chat,
                    anchor_id,
                    anchor_from_me,
                    anchor_ts,
                    count,
                } => {
                    let Ok(jid) = chat.parse::<Jid>() else { return };
                    if let Err(e) = client
                        .fetch_message_history(
                            &jid,
                            &anchor_id,
                            anchor_from_me,
                            anchor_ts * 1000,
                            count,
                        )
                        .await
                    {
                        log::warn!("history request failed: {e}");
                    }
                }
                Command::Edit { chat, id, text } => edit(&client, &state, chat, id, text).await,
                Command::DeleteForEveryone { chat, id } => {
                    delete_for_everyone(&client, &state, chat, id).await
                }
                Command::DeleteForMe {
                    chat,
                    id,
                    from_me,
                    sender,
                    ts,
                } => delete_for_me(&client, &state, chat, id, from_me, sender, ts).await,
            }
            repaint();
        });
    }
}

fn now_ts() -> i64 {
    chrono::Utc::now().timestamp()
}

fn local_id() -> String {
    format!(
        "local-{}",
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
    )
}

/// Replace the optimistic local id with the server id (or mark as failed).
fn finish_send(state: &Shared, chat: &str, local_id: &str, result: Result<String, String>) {
    let mut st = state.lock().unwrap();
    if let Some(m) = st.data.find_msg_mut(chat, local_id) {
        match result {
            Ok(id) => m.id = id,
            Err(e) => m.text = format!("{}\n⚠ Not sent: {e}", m.text).trim().to_string(),
        }
    }
    st.data.dirty = true;
}

/// What a reply to message `id` carries: the `ContextInfo` for the outgoing message
/// (quoting the original like WhatsApp Web does) and the quote for the local echo.
fn reply_context(st: &AppState, chat: &str, id: &str) -> Option<(wa::ContextInfo, Quote)> {
    let chat = st.data.canonical(chat);
    let orig = st
        .data
        .chats
        .get(&chat)?
        .messages
        .iter()
        .rev()
        .find(|m| m.id == id)?;
    if orig.id.starts_with("local-") || orig.deleted {
        return None;
    }
    let body = match &orig.media {
        Some(m) if !m.proto.is_empty() => media::stored_message(m)?,
        _ => wa::Message::text(&orig.text),
    };
    let participant = if orig.from_me {
        st.data
            .me
            .iter()
            .find(|j| j.ends_with("@s.whatsapp.net"))
            .or(st.data.me.first())
            .cloned()
    } else if is_group(&chat) {
        orig.sender_jid.clone()
    } else {
        Some(chat.clone())
    };
    let context = wa::ContextInfo {
        stanza_id: Some(id.to_string()),
        participant: participant.clone(),
        quoted_message: whatsapp_rust::waproto::buffa::MessageField::from_box(
            body.prepare_for_quote(),
        ),
        ..Default::default()
    };
    let quote = Quote {
        id: id.to_string(),
        sender_jid: participant,
        text: orig.text.clone(),
        kind: orig.media.as_ref().map(|m| m.kind),
        seconds: orig.media.as_ref().map_or(0, |m| m.seconds),
        file_name: orig.media.as_ref().and_then(|m| m.file_name.clone()),
        thumb: orig.media.as_ref().and_then(|m| m.thumb.clone()),
    };
    Some((context, quote))
}

async fn send_text(
    client: &Client,
    state: &Shared,
    repaint: &Notify,
    chat: String,
    text: String,
    reply_to: Option<String>,
    preview: bool,
) {
    let jid: Jid = match chat.parse() {
        Ok(j) => j,
        Err(e) => return toast(state, format!("Invalid chat {chat}: {e}")),
    };
    let reply = reply_to.and_then(|r| reply_context(&state.lock().unwrap(), &chat, &r));
    let (context, quote) = reply.unzip();
    // Optimistic local echo so the UI updates instantly.
    let id = local_id();
    state.lock().unwrap().data.push_message(
        &chat,
        Msg {
            id: id.clone(),
            from_me: true,
            sender_jid: None,
            sender: None,
            text: text.clone(),
            ts: now_ts(),
            media: None,
            edited: false,
            deleted: false,
            quote,
            link: None,
        },
        false,
    );
    let link = if preview {
        crate::preview::first_link(&text).map(str::to_string)
    } else {
        None
    };
    let fetched = match link {
        Some(l) => wait_preview(state, &l).await,
        None => None,
    };
    let Some(f) = fetched else {
        let body = match context {
            Some(c) => wa::Message::text_with_context(&text, c),
            None => wa::Message::text(&text),
        };
        let res = client.send_message(jid, body).await;
        return finish_send(
            state,
            &chat,
            &id,
            res.map(|r| r.message_id).map_err(|e| e.to_string()),
        );
    };

    // Show the card on our copy right away, while the thumbnail uploads.
    {
        let mut st = state.lock().unwrap();
        if let Some(m) = st.data.find_msg_mut(&chat, &id) {
            m.link = Some(LinkPreview {
                url: f.matched.clone(),
                title: f.title.clone(),
                description: f.description.clone(),
                thumb: f.thumb_path.clone(),
                wide: f.wide,
            });
        }
    }
    repaint();

    use whatsapp_rust::waproto::buffa::MessageField;
    let mut ext = wa::message::ExtendedTextMessage {
        text: Some(text.clone()),
        matched_text: Some(f.matched.clone()),
        title: Some(f.title.clone()).filter(|s| !s.is_empty()),
        description: Some(f.description.clone()).filter(|s| !s.is_empty()),
        jpeg_thumbnail: f.thumb.clone(),
        preview_type: Some(wa::message::extended_text_message::PreviewType::NONE),
        context_info: context.map(MessageField::some).unwrap_or_default(),
        ..Default::default()
    };
    // The large thumbnail goes up like media, encrypted; phones show it as a big card.
    if let Some((hq, w, h)) = &f.hq {
        match client
            .upload(
                hq.clone(),
                whatsapp_rust::download::MediaType::LinkThumbnail,
                UploadOptions::default(),
            )
            .await
        {
            Ok(up) => {
                ext.thumbnail_direct_path = Some(up.direct_path);
                ext.thumbnail_sha256 = Some(up.file_sha256.to_vec());
                ext.thumbnail_enc_sha256 = Some(up.file_enc_sha256.to_vec());
                ext.media_key = Some(up.media_key.to_vec());
                ext.media_key_timestamp = Some(up.media_key_timestamp);
                ext.thumbnail_width = Some(*w);
                ext.thumbnail_height = Some(*h);
            }
            Err(e) => log::warn!("link thumbnail upload failed, sending the small one only: {e}"),
        }
    }
    let body = wa::Message {
        extended_text_message: MessageField::some(ext),
        ..Default::default()
    };
    let res = client.send_message(jid, body).await;
    finish_send(
        state,
        &chat,
        &id,
        res.map(|r| r.message_id).map_err(|e| e.to_string()),
    );
}

/// Mark `link` as loading and build its preview, unless it is already known.
/// Returns true when the caller should run `fetch_preview`.
pub fn claim_preview(st: &mut AppState, link: &str) -> bool {
    if st.previews.contains_key(link) {
        return false;
    }
    // A small cache: drop finished entries now and then.
    if st.previews.len() >= 64 {
        st.previews.retain(|_, p| matches!(p, Preview::Loading));
    }
    st.previews.insert(link.to_string(), Preview::Loading);
    true
}

async fn fetch_preview(state: &Shared, link: String) {
    let l = link.clone();
    let preview = match tokio::task::spawn_blocking(move || crate::preview::fetch(&l)).await {
        Ok(Ok(f)) => Preview::Ready(Arc::new(f)),
        Ok(Err(e)) => {
            log::info!("no preview for {link}: {e}");
            Preview::None
        }
        Err(_) => Preview::None,
    };
    state.lock().unwrap().previews.insert(link, preview);
}

/// The preview of `link`, building it if the composer had not (sent before the typing
/// pause). Gives up after a few seconds so a slow site doesn't hold the message back.
async fn wait_preview(state: &Shared, link: &str) -> Option<Arc<Fetched>> {
    if claim_preview(&mut state.lock().unwrap(), link) {
        let (state, link) = (state.clone(), link.to_string());
        tokio::spawn(async move { fetch_preview(&state, link).await });
    }
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        let current = state.lock().unwrap().previews.get(link).cloned();
        match current {
            Some(Preview::Ready(f)) => return Some(f),
            Some(Preview::Loading) if std::time::Instant::now() < deadline => {}
            _ => return None,
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

async fn send_media(
    client: &Client,
    state: &Shared,
    repaint: &Notify,
    chat: String,
    o: Outgoing,
    caption: String,
    reply_to: Option<String>,
) {
    let jid: Jid = match chat.parse() {
        Ok(j) => j,
        Err(e) => return toast(state, format!("Invalid chat {chat}: {e}")),
    };
    let reply = reply_to.and_then(|r| reply_context(&state.lock().unwrap(), &chat, &r));
    let (context, quote) = reply.unzip();
    let id = local_id();

    // Keep a local copy so the message can be shown/played immediately and later.
    let mut media = Media {
        kind: o.kind,
        mime: o.mime.clone(),
        file_name: (o.kind == MediaKind::Document).then(|| o.file_name.clone()),
        size: o.data.len() as u64,
        width: o.width,
        height: o.height,
        seconds: o.seconds,
        proto: String::new(),
        thumb: None,
        local: None,
    };
    let local = media::local_path(&id, &media);
    let local = if std::fs::write(&local, &o.data).is_ok() {
        Some(local.to_string_lossy().into_owned())
    } else {
        o.source.as_ref().map(|p| p.to_string_lossy().into_owned())
    };
    media.local = local;
    if let Some(t) = &o.thumbnail {
        let p = media_dir().join(format!("{}.thumb.jpg", safe_name(&id)));
        if std::fs::write(&p, t).is_ok() {
            media.thumb = Some(p.to_string_lossy().into_owned());
        }
    }
    state.lock().unwrap().data.push_message(
        &chat,
        Msg {
            id: id.clone(),
            from_me: true,
            sender_jid: None,
            sender: None,
            text: caption.clone(),
            ts: now_ts(),
            media: Some(media),
            edited: false,
            deleted: false,
            quote,
            link: None,
        },
        false,
    );
    {
        let mut st = state.lock().unwrap();
        st.downloading.insert(id.clone()); // shows a spinner while uploading
    }
    repaint();

    let result = async {
        let up = client
            .upload(
                o.data.clone(),
                media::media_type(o.kind),
                UploadOptions::default(),
            )
            .await
            .map_err(|e| format!("upload failed: {e}"))?;
        let mut msg = media::build_message(&o, &up, &caption);
        let proto = media::extract(&msg, &id).map(|(m, _)| m.proto);
        if let Some(c) = context {
            msg.set_context_info(c);
        }
        let sent = client
            .send_message(jid, msg)
            .await
            .map_err(|e| e.to_string())?;
        Ok::<_, String>((sent.message_id, proto))
    }
    .await;

    let mut st = state.lock().unwrap();
    st.downloading.remove(&id);
    if let Ok((_, Some(proto))) = &result
        && let Some(m) = st.data.find_msg_mut(&chat, &id)
        && let Some(media) = &mut m.media
    {
        media.proto = proto.clone();
    }
    drop(st);
    finish_send(state, &chat, &id, result.map(|r| r.0));
}

async fn download(
    client: &Client,
    state: &Shared,
    repaint: &Notify,
    limit: &Semaphore,
    chat: String,
    id: String,
) {
    let permit = limit.acquire().await;
    let (media, from_me, sender) = {
        let mut st = state.lock().unwrap();
        if st.downloading.contains(&id) {
            return;
        }
        let Some(m) = st.data.find_msg_mut(&chat, &id) else {
            return;
        };
        let Some(media) = m.media.clone() else { return };
        let (from_me, sender) = (m.from_me, m.sender_jid.clone());
        if media.proto.is_empty() {
            return;
        }
        st.downloading.insert(id.clone());
        (media, from_me, sender)
    };
    let result = match media::download(client, &id, &media).await {
        Ok(path) => Ok(path),
        // Only an expired reference is worth a re-upload; other errors (network) are shown as is.
        Err(e) if media::is_expired(&e) => {
            log::info!(
                "media of {id} expired on the CDN ({e}), asking the phone to upload it again"
            );
            // The phone can take a while: let other downloads through and tell the user.
            drop(permit);
            state.lock().unwrap().asking_phone.insert(id.clone());
            repaint();
            let fresh = reupload(
                client,
                state,
                &chat,
                &id,
                &media,
                from_me,
                sender.as_deref(),
            )
            .await;
            state.lock().unwrap().asking_phone.remove(&id);
            repaint();
            match fresh {
                Ok(fresh) => {
                    let _permit = limit.acquire().await;
                    media::download(client, &id, &fresh)
                        .await
                        .map_err(|e| format!("Download failed: {e}"))
                }
                Err(msg) => Err(msg),
            }
        }
        Err(e) => Err(format!("Download failed: {e}")),
    };
    let mut st = state.lock().unwrap();
    st.downloading.remove(&id);
    match result {
        Ok(path) => {
            if let Some(m) = st.data.find_msg_mut(&chat, &id)
                && let Some(media) = &mut m.media
            {
                media.local = Some(path);
            }
            st.data.dirty = true;
        }
        Err(e) => {
            log::warn!("download {id} failed: {e}");
            st.failed.insert(id);
            st.toast = Some(e);
        }
    }
}

/// Get a new direct path for expired media from the phone and store it, so later downloads use
/// it. Returns the updated media, or a message for the user.
async fn reupload(
    client: &Client,
    state: &Shared,
    chat: &str,
    id: &str,
    media: &Media,
    from_me: bool,
    sender: Option<&str>,
) -> Result<Media, String> {
    let Some(media_key) = media::media_key(media) else {
        return Err("Download failed: the media has no key".into());
    };
    let chat_lid = state.lock().unwrap().data.lid_of(chat);
    let expired = Expired {
        id,
        chat,
        chat_lid: chat_lid.as_deref(),
        from_me,
        sender,
        media_key: &media_key,
    };
    let direct_path = reupload::request(client, &expired).await?;
    log::info!("phone uploaded the media of {id} again");
    let Some(proto) = media::with_direct_path(media, &direct_path) else {
        return Err("Download failed: could not update the media path".into());
    };
    let mut st = state.lock().unwrap();
    if let Some(m) = st.data.find_msg_mut(chat, id)
        && let Some(stored) = &mut m.media
    {
        stored.proto = proto.clone();
    }
    st.data.dirty = true;
    Ok(Media {
        proto,
        ..media.clone()
    })
}

async fn fetch_avatar(client: &Client, state: &Shared, jid: String) {
    let path = avatar_dir().join(format!("{}.jpg", safe_name(&jid)));
    let none_marker = path.with_extension("none");
    let fresh = |p: &PathBuf| {
        std::fs::metadata(p)
            .and_then(|m| m.modified())
            .map(|t| t.elapsed().unwrap_or_default() < Duration::from_secs(3 * 24 * 3600))
            .unwrap_or(false)
    };
    let set = |a: Avatar| {
        state.lock().unwrap().avatars.insert(jid.clone(), a);
    };
    if fresh(&path) {
        return set(Avatar::Path(path.to_string_lossy().into_owned()));
    }
    if fresh(&none_marker) {
        return set(Avatar::None);
    }
    let Ok(j) = jid.parse::<Jid>() else {
        return set(Avatar::None);
    };
    match client.contacts().get_profile_picture(&j, true).await {
        Ok(Some(pic)) if !pic.url.is_empty() => {
            let url = pic.url.clone();
            let bytes = tokio::task::spawn_blocking(move || -> anyhow::Result<Vec<u8>> {
                Ok(ureq::get(&url).call()?.into_body().read_to_vec()?)
            })
            .await;
            match bytes {
                Ok(Ok(b)) if std::fs::write(&path, &b).is_ok() => {
                    let _ = std::fs::remove_file(&none_marker);
                    set(Avatar::Path(path.to_string_lossy().into_owned()))
                }
                _ => set(Avatar::None),
            }
        }
        Ok(_) => {
            let _ = std::fs::write(&none_marker, b"");
            set(Avatar::None)
        }
        Err(e) => {
            log::debug!("profile picture for {jid}: {e}");
            // Use a stale picture if we have one; otherwise show initials.
            if path.exists() {
                set(Avatar::Path(path.to_string_lossy().into_owned()))
            } else {
                set(Avatar::None)
            }
        }
    }
}

async fn edit(client: &Client, state: &Shared, chat: String, id: String, text: String) {
    let Ok(jid) = chat.parse::<Jid>() else { return };
    let old = {
        let mut st = state.lock().unwrap();
        let old = st
            .data
            .find_msg_mut(&chat, &id)
            .map(|m| (m.text.clone(), m.edited));
        st.data.apply_edit(&chat, &id, &text);
        old
    };
    if let Err(e) = client
        .edit_message(jid, id.clone(), wa::Message::text(&text))
        .await
    {
        // Roll back the optimistic edit.
        let mut st = state.lock().unwrap();
        if let (Some(m), Some((t, edited))) = (st.data.find_msg_mut(&chat, &id), old) {
            m.text = t;
            m.edited = edited;
        }
        st.toast = Some(format!("Could not edit message: {e}"));
    }
}

async fn delete_for_everyone(client: &Client, state: &Shared, chat: String, id: String) {
    let Ok(jid) = chat.parse::<Jid>() else { return };
    match client
        .revoke_message(jid, id.clone(), whatsapp_rust::send::RevokeType::Sender)
        .await
    {
        Ok(()) => state.lock().unwrap().data.apply_revoke(&chat, &id),
        Err(e) => toast(state, format!("Could not delete message: {e}")),
    }
}

async fn delete_for_me(
    client: &Client,
    state: &Shared,
    chat: String,
    id: String,
    from_me: bool,
    sender: Option<String>,
    ts: i64,
) {
    // Remove locally right away; also sync the deletion to your other devices.
    state.lock().unwrap().data.remove_message(&chat, &id);
    if id.starts_with("local-") {
        return;
    }
    let Ok(jid) = chat.parse::<Jid>() else { return };
    let sender = sender.and_then(|s| s.parse::<Jid>().ok());
    if let Err(e) = client
        .chat_actions()
        .delete_message_for_me(&jid, sender.as_ref(), &id, from_me, true, Some(ts))
        .await
    {
        log::warn!("delete for me sync failed: {e}");
    }
}

async fn mark_read(client: &Client, chat: String, ids: Vec<(String, Option<String>)>) {
    let Ok(chat_jid) = chat.parse::<Jid>() else {
        return;
    };
    // Read receipts are grouped per sender (required for groups).
    let mut by_sender: std::collections::HashMap<Option<String>, Vec<String>> = Default::default();
    for (id, sender) in ids {
        by_sender.entry(sender).or_default().push(id);
    }
    for (sender, ids) in by_sender {
        let sender_jid = sender.and_then(|s| s.parse::<Jid>().ok());
        let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
        if let Err(e) = client
            .mark_as_read(&chat_jid, sender_jid.as_ref(), &refs)
            .await
        {
            log::warn!("mark_as_read failed: {e}");
        }
    }
}

/// Load all group names in one request.
async fn refresh_groups(client: &Client, state: &Shared) {
    match client.groups().get_participating().await {
        Ok(groups) => {
            let mut st = state.lock().unwrap();
            for (jid, meta) in groups {
                if !meta.subject.is_empty() {
                    let chat = st.data.chat_mut(&jid.to_string());
                    chat.name = Some(meta.subject.clone());
                }
            }
        }
        Err(e) => log::warn!("fetching groups failed: {e}"),
    }
}

async fn handle_event(state: &Shared, event: &Event, client: &Arc<Client>) {
    match event {
        Event::PairingQrCode(q) => set_status(state, Status::Qr(q.code.clone())),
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
            let (client, state) = (client.clone(), state.clone());
            tokio::spawn(async move { refresh_groups(&client, &state).await });
        }
        Event::OfflineSyncCompleted(_) => set_status(state, Status::Connected),
        Event::Disconnected(_) => set_status(state, Status::Disconnected("Reconnecting…".into())),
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
            let path = avatar_dir().join(format!("{}.jpg", safe_name(&jid)));
            let _ = std::fs::remove_file(&path);
            let _ = std::fs::remove_file(path.with_extension("none"));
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

/// Body text and media for a message, or `None` for messages that should not
/// be shown as a bubble (reactions, protocol/control messages, etc.).
fn content(message: &wa::Message, id: &str) -> Option<(String, Option<Media>)> {
    if let Some((media, caption)) = media::extract(message, id) {
        return Some((caption, Some(media)));
    }
    if let Some(t) = message.text_content() {
        return Some((t.to_string(), None));
    }
    let base = message.get_base_message();
    if base.location_message.is_set() || base.live_location_message.is_set() {
        return Some(("📍 Location".into(), None));
    }
    if let Some(m) = base.contact_message.as_option() {
        return Some((
            format!("👤 {}", m.display_name.as_deref().unwrap_or("Contact")),
            None,
        ));
    }
    None
}

/// The message a reply quotes, read from the `ContextInfo` of its body.
fn quote_of(message: &wa::Message, id: &str) -> Option<Quote> {
    let base = message.get_base_message();
    macro_rules! ctx {
        ($($field:ident),+) => {{
            let mut found: Option<&wa::ContextInfo> = None;
            $(
                if found.is_none()
                    && let Some(m) = base.$field.as_option()
                    && let Some(c) = m.context_info.as_option()
                {
                    found = Some(c);
                }
            )+
            found
        }};
    }
    let ctx = ctx!(
        extended_text_message,
        image_message,
        video_message,
        ptv_message,
        audio_message,
        document_message,
        sticker_message,
        location_message,
        live_location_message,
        contact_message,
        contacts_array_message
    )?;
    let quoted_id = ctx.stanza_id.clone().filter(|s| !s.is_empty())?;
    let quoted = ctx.quoted_message.as_option()?;
    // Thumbnails of quoted media are saved under the reply's id.
    let (text, media) = content(quoted, &format!("{id}.quote")).unwrap_or_default();
    Some(Quote {
        id: quoted_id,
        sender_jid: ctx
            .participant
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(strip_device),
        text,
        kind: media.as_ref().map(|m| m.kind),
        seconds: media.as_ref().map_or(0, |m| m.seconds),
        file_name: media.as_ref().and_then(|m| m.file_name.clone()),
        thumb: media.and_then(|m| m.thumb),
    })
}

/// The link preview card the sender attached to a text message, if any.
fn link_of(message: &wa::Message, id: &str) -> Option<LinkPreview> {
    let m = message
        .get_base_message()
        .extended_text_message
        .as_option()?;
    let clean = |s: &Option<String>| s.as_deref().unwrap_or_default().trim().to_string();
    let url = clean(&m.matched_text);
    let (title, description) = (clean(&m.title), clean(&m.description));
    // A bare link with nothing to show (the sender's app had no preview).
    if url.is_empty() || (title.is_empty() && description.is_empty()) {
        return None;
    }
    let thumb = media::write_thumb(&format!("{id}.link"), &m.jpeg_thumbnail, "jpg");
    let wide = thumb
        .as_ref()
        .and_then(|p| image::image_dimensions(p).ok())
        .is_some_and(|(w, h)| w * 10 >= h * 13);
    Some(LinkPreview {
        url,
        title,
        description,
        thumb,
        wide,
    })
}

/// Handles edits and "deleted for everyone". Returns true if the message was one.
fn apply_protocol(st: &mut AppState, chat: &str, message: &wa::Message) -> bool {
    use wa::message::protocol_message::Type;
    let Some(p) = message.get_base_message().protocol_message.as_option() else {
        return false;
    };
    let Some(target) = p.key.as_option().and_then(|k| k.id.clone()) else {
        return true;
    };
    match p.r#type {
        Some(Type::REVOKE) => st.data.apply_revoke(chat, &target),
        Some(Type::MESSAGE_EDIT) => {
            if let Some(new) = p.edited_message.as_option() {
                let text = new
                    .text_content()
                    .or_else(|| new.get_caption())
                    .unwrap_or_default()
                    .to_string();
                st.data.apply_edit(chat, &target, &text);
                // The edited text carries its own preview (or none if the link was removed).
                let link = link_of(new, &format!("{target}.edit"));
                let chat = st.data.canonical(chat);
                if let Some(m) = st.data.find_msg_mut(&chat, &target) {
                    m.link = link;
                }
            }
        }
        _ => {}
    }
    true
}

fn ingest_live(st: &mut AppState, message: &wa::Message, info: &MessageInfo) {
    if apply_protocol(st, &info.source.chat.to_string(), message) {
        return;
    }
    let id = info.id.to_string();
    let Some((text, media)) = content(message, &id) else {
        return;
    };
    let src = &info.source;
    let chat = src.chat.to_string();
    let sender = strip_device(&src.sender.to_string());

    // Learn LID <-> phone number pairs so DMs don't split into two chats.
    if !src.is_group {
        let alt = if src.is_from_me {
            &src.recipient_alt
        } else {
            &src.sender_alt
        };
        if let Some(alt) = alt {
            let (a, b) = (chat.clone(), alt.to_string());
            if a.ends_with("@lid") {
                st.data.add_lid_mapping(&a, &b);
            } else if b.ends_with("@lid") {
                st.data.add_lid_mapping(&b, &a);
            }
        }
    }
    if !src.is_from_me && !info.push_name.is_empty() {
        st.data.set_name(&sender, &info.push_name, false);
    }
    let msg = Msg {
        id,
        from_me: src.is_from_me,
        sender_jid: src.is_group.then(|| sender.clone()),
        sender: (src.is_group && !info.push_name.is_empty()).then(|| info.push_name.clone()),
        text,
        ts: info.timestamp.timestamp(),
        media,
        edited: false,
        deleted: false,
        quote: quote_of(message, &info.id.to_string()),
        link: link_of(message, &info.id.to_string()),
    };
    st.data.push_message(&chat, msg, true);
}

fn ingest_history(st: &mut AppState, sync: &wa::HistorySync) {
    for m in &sync.phone_number_to_lid_mappings {
        if let (Some(pn), Some(lid)) = (&m.pn_jid, &m.lid_jid) {
            st.data.add_lid_mapping(lid, pn);
        }
    }
    for p in &sync.pushnames {
        if let (Some(id), Some(name)) = (&p.id, &p.pushname) {
            st.data.set_name(id, name, false);
        }
    }
    for conv in &sync.conversations {
        if let (Some(lid), Some(pn)) = (&conv.lid_jid, &conv.pn_jid) {
            st.data.add_lid_mapping(lid, pn);
        }
        let chat_jid = st.data.canonical(&conv.id);
        if chat_jid.ends_with("@broadcast") || chat_jid.ends_with("@newsletter") {
            continue;
        }
        let group = is_group(&chat_jid);
        for hm in &conv.messages {
            let Some(wmi) = hm.message.as_option() else {
                continue;
            };
            let Some(key) = wmi.key.as_option() else {
                continue;
            };
            let Some(inner) = wmi.message.as_option() else {
                continue;
            };
            if apply_protocol(st, &chat_jid, inner) {
                continue;
            }
            let id = key.id.clone().unwrap_or_default();
            let Some((text, media)) = content(inner, &id) else {
                continue;
            };
            let from_me = key.from_me.unwrap_or(false);
            let sender_jid = if group {
                key.participant
                    .clone()
                    .or_else(|| wmi.participant.clone())
                    .map(|s| strip_device(&s))
            } else {
                None
            };
            if let (Some(s), Some(n)) = (&sender_jid, &wmi.push_name) {
                st.data.set_name(s, n, false);
            } else if !group
                && !from_me
                && let Some(n) = &wmi.push_name
            {
                // In 1:1 chats the sender is the chat itself.
                st.data.set_name(&chat_jid, n, false);
            }
            let msg = Msg {
                id,
                from_me,
                sender_jid,
                sender: if group { wmi.push_name.clone() } else { None },
                text,
                ts: wmi.message_timestamp.unwrap_or(0) as i64,
                media,
                edited: false,
                deleted: false,
                quote: quote_of(inner, &key.id.clone().unwrap_or_default()),
                link: link_of(inner, &key.id.clone().unwrap_or_default()),
            };
            st.data.push_message(&chat_jid, msg, false);
        }
        let ts = conv
            .conversation_timestamp
            .or(conv.last_msg_timestamp)
            .unwrap_or(0) as i64;
        let chat = st.data.chat_mut(&chat_jid);
        chat.last_ts = chat.last_ts.max(ts);
        chat.unread = conv.unread_count.unwrap_or(chat.unread);
        if let Some(name) = conv.name.as_ref().or(conv.display_name.as_ref())
            && !name.is_empty()
            && !is_masked_number(name)
        {
            chat.name = Some(name.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wa::message::protocol_message::Type;

    const ANA: &str = "34600000001@s.whatsapp.net";
    const ANA_LID: &str = "111@lid";
    const GROUP: &str = "123@g.us";

    fn info(id: &str, chat: &str, sender: &str) -> MessageInfo {
        let mut info = MessageInfo {
            id: id.into(),
            push_name: "Ana".into(),
            timestamp: chrono::DateTime::from_timestamp(1000, 0).unwrap(),
            ..Default::default()
        };
        info.source.chat = chat.parse().unwrap();
        info.source.sender = sender.parse().unwrap();
        info.source.is_group = is_group(chat);
        info
    }

    fn protocol(kind: Type, target: &str, edited: Option<wa::Message>) -> wa::Message {
        wa::Message {
            protocol_message: wa::message::ProtocolMessage {
                key: wa::MessageKey {
                    id: Some(target.into()),
                    ..Default::default()
                }
                .into(),
                r#type: Some(kind),
                edited_message: edited.map(Into::into).unwrap_or_default(),
                ..Default::default()
            }
            .into(),
            ..Default::default()
        }
    }

    fn messages<'a>(st: &'a AppState, chat: &str) -> &'a [Msg] {
        st.data.chats.get(chat).map_or(&[], |c| &c.messages)
    }

    #[test]
    fn a_received_text_is_stored_with_its_sender() {
        let mut st = AppState::default();
        let from = "34600000001:4@s.whatsapp.net";
        ingest_live(
            &mut st,
            &wa::Message::text("hello"),
            &info("a", GROUP, from),
        );
        let m = &messages(&st, GROUP)[0];
        assert_eq!((m.text.as_str(), m.ts, m.from_me), ("hello", 1000, false));
        assert_eq!(m.sender_jid.as_deref(), Some(ANA));
        assert_eq!(st.data.chats[GROUP].unread, 1);
        assert_eq!(st.data.display_name(ANA), "Ana");
    }

    #[test]
    fn a_direct_message_teaches_the_other_form_of_the_contact() {
        let mut st = AppState::default();
        let mut i = info("a", ANA_LID, ANA_LID);
        i.source.sender_alt = Some(ANA.parse().unwrap());
        ingest_live(&mut st, &wa::Message::text("hello"), &i);
        assert_eq!(messages(&st, ANA).len(), 1);
        assert!(messages(&st, ANA_LID).is_empty());
    }

    #[test]
    fn edits_and_revokes_change_the_original() {
        let mut st = AppState::default();
        ingest_live(&mut st, &wa::Message::text("helo"), &info("a", ANA, ANA));
        let edit = protocol(Type::MESSAGE_EDIT, "a", Some(wa::Message::text("hello")));
        ingest_live(&mut st, &edit, &info("b", ANA, ANA));
        assert_eq!(messages(&st, ANA).len(), 1);
        assert!(messages(&st, ANA)[0].edited);
        assert_eq!(messages(&st, ANA)[0].text, "hello");

        ingest_live(
            &mut st,
            &protocol(Type::REVOKE, "a", None),
            &info("c", ANA, ANA),
        );
        assert!(messages(&st, ANA)[0].deleted);
    }

    #[test]
    fn messages_without_content_are_not_shown() {
        let mut st = AppState::default();
        ingest_live(&mut st, &wa::Message::default(), &info("a", ANA, ANA));
        assert!(messages(&st, ANA).is_empty());
    }

    #[test]
    fn a_reply_quotes_the_original_message() {
        let mut st = AppState::default();
        st.data.me = vec!["34600000009@s.whatsapp.net".into()];
        ingest_live(
            &mut st,
            &wa::Message::text("question"),
            &info("a", ANA, ANA),
        );
        let (context, quote) = reply_context(&st, ANA, "a").unwrap();
        assert_eq!(context.stanza_id.as_deref(), Some("a"));
        assert_eq!(context.participant.as_deref(), Some(ANA));
        assert_eq!(quote.text, "question");

        let reply = wa::Message::text_with_context("answer", context);
        let read = quote_of(&reply, "b").unwrap();
        assert_eq!((read.id.as_str(), read.text.as_str()), ("a", "question"));
        assert_eq!(read.sender_jid.as_deref(), Some(ANA));
    }

    #[test]
    fn messages_not_sent_yet_or_deleted_cannot_be_quoted() {
        let mut st = AppState::default();
        ingest_live(&mut st, &wa::Message::text("x"), &info("local-1", ANA, ANA));
        ingest_live(&mut st, &wa::Message::text("y"), &info("b", ANA, ANA));
        st.data.apply_revoke(ANA, "b");
        assert!(reply_context(&st, ANA, "local-1").is_none());
        assert!(reply_context(&st, ANA, "b").is_none());
    }

    #[test]
    fn history_brings_chats_names_and_unread_counts() {
        let mut st = AppState::default();
        let message = |id: &str, ts: u64| wa::HistorySyncMsg {
            message: wa::WebMessageInfo {
                key: wa::MessageKey {
                    id: Some(id.into()),
                    ..Default::default()
                }
                .into(),
                message: wa::Message::text(id).into(),
                message_timestamp: Some(ts),
                push_name: Some("Ana".into()),
                ..Default::default()
            }
            .into(),
            ..Default::default()
        };
        let chat = |id: &str| wa::Conversation {
            id: id.into(),
            messages: vec![message("b", 20), message("a", 10)],
            unread_count: Some(2),
            conversation_timestamp: Some(20),
            ..Default::default()
        };
        let sync = wa::HistorySync {
            conversations: vec![chat(ANA), chat("status@broadcast")],
            ..Default::default()
        };
        ingest_history(&mut st, &sync);
        let ids: Vec<_> = messages(&st, ANA).iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["a", "b"]);
        assert_eq!(
            (st.data.chats[ANA].unread, st.data.chats[ANA].last_ts),
            (2, 20)
        );
        assert_eq!(st.data.display_name(ANA), "Ana");
        assert_eq!(st.data.chats.len(), 1);
    }

    #[test]
    fn a_sent_message_gets_its_id_or_an_error() {
        let state: Shared = Arc::default();
        for id in ["local-1", "local-2"] {
            ingest_live(
                &mut state.lock().unwrap(),
                &wa::Message::text("hi"),
                &info(id, ANA, ANA),
            );
        }
        finish_send(&state, ANA, "local-1", Ok("real".into()));
        finish_send(&state, ANA, "local-2", Err("offline".into()));
        let st = state.lock().unwrap();
        assert_eq!(messages(&st, ANA)[0].id, "real");
        assert!(messages(&st, ANA)[1].text.contains("⚠ Not sent: offline"));
    }

    #[test]
    fn a_link_preview_is_built_only_once() {
        let mut st = AppState::default();
        assert!(claim_preview(&mut st, "https://example.com"));
        assert!(!claim_preview(&mut st, "https://example.com"));
    }
}
