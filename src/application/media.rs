//! Downloading the files of the messages and the profile pictures.

use super::Avatar;
use super::commands::Context;
use super::opening;
use super::ports::{Attachments, DownloadError, ExpiredMedia, Pictures, SavedPicture};
use crate::domain::Media;
use crate::texts::{TextKey, localized_with};

pub async fn download(cx: &Context, attachments: &dyn Attachments, chat: &str, id: &str) {
    let permit = cx.downloads.acquire().await;
    let (media, from_me, sender) = {
        let mut st = cx.state.lock().unwrap();
        if st.downloading.contains(id) {
            return;
        }
        let Some(m) = st.data.find_msg_mut(chat, id) else {
            return;
        };
        let Some(media) = m.media.clone().filter(|m| !m.proto.is_empty()) else {
            return;
        };
        let found = (media, m.from_me, m.sender_jid.clone());
        st.downloading.insert(id.to_string());
        found
    };
    let data = match attachments.download(&media).await {
        Ok(data) => Ok(data),
        // Only an expired reference is worth a re-upload; other errors (network) are shown as is.
        Err(DownloadError::Expired(e)) => {
            log::info!("media of {id} expired ({e}), asking the phone to upload it again");
            // The phone can take a while: let other downloads through and tell the user.
            drop(permit);
            cx.state.lock().unwrap().asking_phone.insert(id.to_string());
            (cx.repaint)();
            let fresh = reupload(
                cx,
                attachments,
                chat,
                id,
                &media,
                from_me,
                sender.as_deref(),
            )
            .await;
            cx.state.lock().unwrap().asking_phone.remove(id);
            (cx.repaint)();
            match fresh {
                Ok(fresh) => {
                    let _permit = cx.downloads.acquire().await;
                    attachments
                        .download(&fresh)
                        .await
                        .map_err(|e| localized_with(TextKey::DownloadFailed, e.to_string()))
                }
                Err(e) => Err(e),
            }
        }
        Err(e) => Err(localized_with(TextKey::DownloadFailed, e.to_string())),
    };
    let saved = data.and_then(|data| {
        cx.files
            .save(id, &media, &data)
            .map_err(|e| localized_with(TextKey::DownloadFailed, e.to_string()))
    });
    let mut st = cx.state.lock().unwrap();
    st.downloading.remove(id);
    match saved {
        Ok(path) => {
            if let Some(m) = st.data.find_msg_mut(chat, id)
                && let Some(media) = &mut m.media
            {
                media.local = Some(path);
            }
            st.data.dirty = true;
            opening::downloaded(&mut st, cx.player.as_ref(), chat, id);
        }
        Err(e) => {
            log::warn!("download {id} failed: {e}");
            st.failed.insert(id.to_string());
            st.after_download.remove(id);
            st.toast = Some(e);
        }
    }
}

/// Get a new location for expired media from the phone and store it, so later downloads use it.
async fn reupload(
    cx: &Context,
    attachments: &dyn Attachments,
    chat: &str,
    id: &str,
    media: &Media,
    from_me: bool,
    sender: Option<&str>,
) -> Result<Media, String> {
    let chat_alias = cx.state.lock().unwrap().data.alias_of(chat);
    let expired = ExpiredMedia {
        id,
        chat,
        chat_alias: chat_alias.as_deref(),
        from_me,
        sender,
        media,
    };
    let fresh = attachments
        .reupload(&expired)
        .await
        .map_err(|e| e.to_string())?;
    log::info!("phone uploaded the media of {id} again");
    let mut st = cx.state.lock().unwrap();
    if let Some(m) = st.data.find_msg_mut(chat, id)
        && let Some(stored) = &mut m.media
    {
        stored.proto = fresh.proto.clone();
    }
    st.data.dirty = true;
    Ok(fresh)
}

pub async fn fetch_picture(cx: &Context, pictures: &dyn Pictures, jid: &str) {
    let _permit = cx.pictures.acquire().await;
    let saved = cx.files.picture(jid);
    let path = match saved {
        SavedPicture::Recent(path) => Some(path),
        SavedPicture::NoPicture => None,
        SavedPicture::Old(_) | SavedPicture::Unknown => match pictures.profile_picture(jid).await {
            Ok(jpeg) => cx
                .files
                .save_picture(jid, jpeg.as_deref())
                .unwrap_or_default(),
            Err(e) => {
                log::debug!("profile picture for {jid}: {e}");
                match saved {
                    SavedPicture::Old(path) => Some(path),
                    _ => None,
                }
            }
        },
    };
    let avatar = path.map_or(Avatar::None, Avatar::Path);
    cx.state
        .lock()
        .unwrap()
        .avatars
        .insert(jid.to_string(), avatar);
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{FakeChannel, context};
    use super::*;

    const ANA: &str = "34600000001@s.whatsapp.net";

    /// A context with a photo to download, message "a" of the chat with Ana.
    fn with_photo(proto: &str) -> Context {
        let cx = context();
        let message = serde_json::json!({
            "id": "a", "from_me": false, "sender": null, "text": "", "ts": 1,
            "media": {"kind": "Image", "mime": "image/jpeg", "proto": proto}
        });
        let message = serde_json::from_value(message).unwrap();
        cx.state
            .lock()
            .unwrap()
            .data
            .push_message(ANA, message, false);
        cx
    }

    fn photo(cx: &Context) -> Media {
        cx.state.lock().unwrap().data.chats[ANA].messages[0]
            .media
            .clone()
            .unwrap()
    }

    #[tokio::test]
    async fn a_downloaded_file_is_kept() {
        let cx = with_photo("good");
        download(&cx, &FakeChannel::default(), ANA, "a").await;
        assert_eq!(photo(&cx).local.as_deref(), Some("/files/a"));
        assert!(cx.state.lock().unwrap().downloading.is_empty());
    }

    #[tokio::test]
    async fn expired_media_is_asked_to_the_phone() {
        let (cx, channel) = (with_photo("expired"), FakeChannel::default());
        download(&cx, &channel, ANA, "a").await;
        assert_eq!(
            channel.calls(),
            ["download expired", "reupload a", "download good"]
        );
        assert_eq!(photo(&cx).local.as_deref(), Some("/files/a"));
        // The new location is stored for later downloads.
        assert_eq!(photo(&cx).proto, "good");
        assert!(cx.state.lock().unwrap().asking_phone.is_empty());
    }

    #[tokio::test]
    async fn a_failed_download_is_reported_and_not_asked_to_the_phone() {
        let (cx, channel) = (with_photo("good"), FakeChannel::offline());
        download(&cx, &channel, ANA, "a").await;
        assert_eq!(channel.calls(), ["download good"]);
        let st = cx.state.lock().unwrap();
        assert!(st.failed.contains("a") && st.downloading.is_empty());
        assert_eq!(st.toast.as_deref(), Some("Download failed: offline"));
    }

    #[tokio::test]
    async fn a_file_that_is_downloading_is_not_downloaded_twice() {
        let (cx, channel) = (with_photo("good"), FakeChannel::default());
        cx.state.lock().unwrap().downloading.insert("a".into());
        download(&cx, &channel, ANA, "a").await;
        assert!(channel.calls().is_empty());
    }

    #[tokio::test]
    async fn a_profile_picture_is_fetched_when_none_is_saved() {
        let cx = context();
        fetch_picture(&cx, &FakeChannel::default(), ANA).await;
        let found = cx.state.lock().unwrap().avatars[ANA].clone();
        assert_eq!(found, Avatar::Path(format!("/pictures/{ANA}")));
    }

    #[tokio::test]
    async fn an_old_picture_is_shown_when_whatsapp_does_not_answer() {
        let cx = context();
        fetch_picture(&cx, &FakeChannel::offline(), "old").await;
        fetch_picture(&cx, &FakeChannel::offline(), ANA).await;
        let st = cx.state.lock().unwrap();
        assert_eq!(st.avatars["old"], Avatar::Path("/pictures/old".into()));
        assert_eq!(st.avatars[ANA], Avatar::None);
    }
}
