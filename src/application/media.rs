//! Downloading the files of the messages and the profile pictures.

use super::commands::Context;
use super::ports::{Attachments, DownloadError, ExpiredMedia, MessageRef, Pictures, SavedPicture};
use super::{AppState, Avatar, messages, opening};
use crate::domain::Media;
use crate::texts::{TextKey, localized_with};
use std::collections::HashSet;

/// The files on their way, by the id of their message.
#[derive(Default)]
pub struct Transfers {
    in_progress: HashSet<String>,
    /// The ones among them that expired and wait to be uploaded again.
    reuploading: HashSet<String>,
    /// Downloads that failed, so we don't retry in a loop.
    failed: HashSet<String>,
}

impl Transfers {
    pub fn start(&mut self, id: &str) {
        self.in_progress.insert(id.to_string());
    }

    pub fn finish(&mut self, id: &str) {
        self.in_progress.remove(id);
        self.reuploading.remove(id);
    }

    fn fail(&mut self, id: &str) {
        self.finish(id);
        self.failed.insert(id.to_string());
    }

    /// The user wants to try again.
    pub fn forget_failure(&mut self, id: &str) {
        self.failed.remove(id);
    }

    pub fn is_in_progress(&self, id: &str) -> bool {
        self.in_progress.contains(id)
    }

    pub fn is_reuploading(&self, id: &str) -> bool {
        self.reuploading.contains(id)
    }

    pub fn has_failed(&self, id: &str) -> bool {
        self.failed.contains(id)
    }
}

/// A file to download, and the message it is from.
struct Wanted {
    media: Media,
    message: MessageRef,
}

pub async fn download(cx: &Context, attachments: &dyn Attachments, chat: &str, id: &str) {
    let permit = cx.downloads.acquire().await;
    let Some(wanted) = start(&mut cx.state(), chat, id) else {
        return;
    };
    let data = match attachments.download(&wanted.media).await {
        // Only an expired source is worth a new upload; other errors (network) are shown as is.
        Err(DownloadError::Expired(e)) => {
            log::info!("media of {id} expired ({e}), asking for it to be uploaded again");
            // That can take a while: let other downloads through.
            drop(permit);
            download_again(cx, attachments, &wanted).await
        }
        other => other.map_err(|e| failure(&e)),
    };
    let saved = data.and_then(|data| {
        let files = &cx.tools.files;
        files
            .save(id, &wanted.media, &data)
            .map_err(|e| failure(&e))
    });
    finish(cx, &wanted.message, saved);
}

/// `None` if there is nothing to download, or it is already on its way.
fn start(st: &mut AppState, chat: &str, id: &str) -> Option<Wanted> {
    if st.transfers.is_in_progress(id) {
        return None;
    }
    let message = st.data.message(chat, id)?;
    let media = message.media.clone().filter(|m| !m.source.is_empty())?;
    let message = messages::reference(st, chat, message);
    st.transfers.start(id);
    Some(Wanted { media, message })
}

fn failure(error: &dyn std::error::Error) -> String {
    localized_with(TextKey::DownloadFailed, error.to_string())
}

/// Wait for expired media to be uploaded, and download it from there.
async fn download_again(
    cx: &Context,
    attachments: &dyn Attachments,
    wanted: &Wanted,
) -> Result<Vec<u8>, String> {
    let id = &wanted.message.id;
    cx.state().transfers.reuploading.insert(id.clone());
    (cx.repaint)();
    let fresh = reupload(cx, attachments, wanted).await;
    cx.state().transfers.reuploading.remove(id);
    (cx.repaint)();
    let fresh = fresh?;
    let _permit = cx.downloads.acquire().await;
    let data = attachments.download(&fresh).await;
    data.map_err(|e| failure(&e))
}

/// Get a new source for expired media and store it, so later downloads use it.
async fn reupload(
    cx: &Context,
    attachments: &dyn Attachments,
    wanted: &Wanted,
) -> Result<Media, String> {
    let message = &wanted.message;
    let chat_alias = cx.state().data.people.alias_of(&message.chat);
    let expired = ExpiredMedia {
        message,
        chat_alias: chat_alias.as_deref(),
        media: &wanted.media,
    };
    let fresh = attachments.reupload(&expired).await;
    let fresh = fresh.map_err(|e| e.to_string())?;
    log::info!("the media of {} was uploaded again", message.id);
    set_source(&mut cx.state(), &message.chat, &message.id, &fresh.source);
    Ok(fresh)
}

/// Where to download the media of a message from now on.
pub fn set_source(st: &mut AppState, chat: &str, id: &str, source: &str) {
    if let Some(m) = st.data.message_mut(chat, id)
        && let Some(media) = &mut m.media
    {
        media.source = source.to_string();
        st.data.dirty = true;
    }
}

/// `saved` is the path of the file, or an error for the user.
fn finish(cx: &Context, message: &MessageRef, saved: Result<String, String>) {
    let MessageRef { chat, id, .. } = message;
    let mut st = cx.state();
    match saved {
        Ok(path) => {
            st.transfers.finish(id);
            if let Some(m) = st.data.message_mut(chat, id)
                && let Some(media) = &mut m.media
            {
                media.local = Some(path);
            }
            st.data.dirty = true;
            opening::downloaded(&mut st, cx.tools.player.as_ref(), chat, id);
        }
        Err(e) => {
            log::warn!("download {id} failed: {e}");
            st.transfers.fail(id);
            st.opening.forget(id);
            st.toast = Some(e);
        }
    }
}

pub async fn fetch_picture(cx: &Context, pictures: &dyn Pictures, id: &str) {
    let _permit = cx.pictures.acquire().await;
    let path = match cx.tools.files.picture(id) {
        SavedPicture::Recent(path) => Some(path),
        SavedPicture::NoPicture => None,
        SavedPicture::Old(path) => ask_for_picture(cx, pictures, id, Some(path)).await,
        SavedPicture::Unknown => ask_for_picture(cx, pictures, id, None).await,
    };
    let avatar = path.map_or(Avatar::None, Avatar::Path);
    cx.state().avatars.insert(id.to_string(), avatar);
}

/// The path of the picture that the channel has now, or the `old` one if it does not answer.
async fn ask_for_picture(
    cx: &Context,
    pictures: &dyn Pictures,
    id: &str,
    old: Option<String>,
) -> Option<String> {
    match pictures.profile_picture(id).await {
        Ok(jpeg) => {
            let saved = cx.tools.files.save_picture(id, jpeg.as_deref());
            saved.unwrap_or_default()
        }
        Err(e) => {
            log::debug!("profile picture for {id}: {e}");
            old
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/media.rs"]
mod tests;
