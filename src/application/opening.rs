//! Opening and playing the files of the messages, downloading them first if needed.

use super::AppState;
use super::ports::Player;
use crate::domain::{Media, MediaKind};

/// What to do with a file once it is downloaded.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AfterDownload {
    Open,
    /// Play it from a fraction (0..=1) of its length.
    Play {
        from: f32,
    },
}

/// A file for the app to show, since each system opens files its own way.
#[derive(Debug, Clone, PartialEq)]
pub struct FileToOpen {
    pub chat: String,
    pub path: String,
    pub kind: MediaKind,
}

/// Do `what` with the file of a message, now if it is here. Returns whether it has to be
/// downloaded, and then `downloaded` does it.
pub fn request(
    st: &mut AppState,
    player: &dyn Player,
    chat: &str,
    id: &str,
    what: AfterDownload,
) -> bool {
    let Some(media) = media(st, chat, id) else {
        return false;
    };
    // Stickers are only seen in the chat.
    if what == AfterDownload::Open && media.kind == MediaKind::Sticker {
        return false;
    }
    if media.local.is_some() {
        act(st, player, chat, id, &media, what);
        return false;
    }
    if st.downloading.contains(id) {
        return false;
    }
    st.failed.remove(id);
    st.after_download.insert(id.to_string(), what);
    true
}

/// The file of a message is here: do what the user asked for, if anything.
pub fn downloaded(st: &mut AppState, player: &dyn Player, chat: &str, id: &str) {
    if let Some(what) = st.after_download.remove(id)
        && let Some(media) = media(st, chat, id)
    {
        act(st, player, chat, id, &media, what);
    }
}

/// Whether a message that is now on screen has to be downloaded without waiting for a click.
pub fn downloads_when_seen(st: &AppState, chat: &str, id: &str) -> bool {
    media(st, chat, id).is_some_and(|m| m.is_picture() && m.local.is_none())
        && !st.downloading.contains(id)
        && !st.failed.contains(id)
}

/// The files to open in `chat`, once. The ones of other chats wait until the user goes back.
pub fn take_files(st: &mut AppState, chat: &str) -> Vec<FileToOpen> {
    st.to_open.extract_if(.., |f| f.chat == chat).collect()
}

fn media(st: &AppState, chat: &str, id: &str) -> Option<Media> {
    let messages = &st.data.chats.get(chat)?.messages;
    messages.iter().rev().find(|m| m.id == id)?.media.clone()
}

fn act(
    st: &mut AppState,
    player: &dyn Player,
    chat: &str,
    id: &str,
    media: &Media,
    what: AfterDownload,
) {
    let Some(path) = media.local.clone() else {
        return;
    };
    match what {
        AfterDownload::Play { from } => player.play(id, &path, from),
        AfterDownload::Open => st.to_open.push(FileToOpen {
            chat: chat.to_string(),
            path,
            kind: media.kind,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::super::commands::Context;
    use super::super::fakes::{FakePlayer, FakeWhatsApp, context_with};
    use super::super::media::download;
    use super::*;
    use std::sync::Arc;

    const ANA: &str = "34600000001@s.whatsapp.net";
    const PLAY: AfterDownload = AfterDownload::Play { from: 0.5 };

    /// A chat with Ana whose message "a" has media of this kind.
    fn with_media(kind: &str) -> (Context, Arc<FakePlayer>) {
        let player = Arc::new(FakePlayer::default());
        let cx = context_with(player.clone());
        let message = serde_json::json!({
            "id": "a", "from_me": false, "sender": null, "text": "", "ts": 1,
            "media": {"kind": kind, "mime": "x/y", "proto": "good"}
        });
        let message = serde_json::from_value(message).unwrap();
        cx.state
            .lock()
            .unwrap()
            .data
            .push_message(ANA, message, false);
        (cx, player)
    }

    fn ask(cx: &Context, what: AfterDownload) -> bool {
        let mut st = cx.state.lock().unwrap();
        request(&mut st, cx.player.as_ref(), ANA, "a", what)
    }

    fn files(cx: &Context, chat: &str) -> Vec<String> {
        let files = take_files(&mut cx.state.lock().unwrap(), chat);
        files.into_iter().map(|f| f.path).collect()
    }

    #[tokio::test]
    async fn audio_plays_when_its_download_ends() {
        let (cx, player) = with_media("Voice");
        assert!(ask(&cx, PLAY));
        assert!(player.0.lock().unwrap().is_empty());
        download(&cx, &FakeWhatsApp::default(), ANA, "a").await;
        assert_eq!(*player.0.lock().unwrap(), ["a /files/a 0.5"]);
        // It is here now, so it plays at once.
        assert!(!ask(&cx, PLAY));
        assert_eq!(player.0.lock().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn a_document_opens_once_and_only_in_its_chat() {
        let (cx, _) = with_media("Document");
        assert!(ask(&cx, AfterDownload::Open));
        download(&cx, &FakeWhatsApp::default(), ANA, "a").await;
        assert!(files(&cx, "other").is_empty());
        assert_eq!(files(&cx, ANA), ["/files/a"]);
        assert!(files(&cx, ANA).is_empty());
    }

    #[tokio::test]
    async fn nothing_opens_after_a_failed_download() {
        let (cx, _) = with_media("Document");
        ask(&cx, AfterDownload::Open);
        download(&cx, &FakeWhatsApp::offline(), ANA, "a").await;
        // Downloaded later for another reason: the old click is forgotten.
        download(&cx, &FakeWhatsApp::default(), ANA, "a").await;
        assert!(files(&cx, ANA).is_empty());
    }

    #[tokio::test]
    async fn only_pictures_download_when_seen_and_not_again_after_failing() {
        let seen = |cx: &Context| downloads_when_seen(&cx.state.lock().unwrap(), ANA, "a");
        assert!(!seen(&with_media("Video").0));
        assert!(seen(&with_media("Sticker").0));
        let (cx, _) = with_media("Image");
        assert!(seen(&cx));
        download(&cx, &FakeWhatsApp::offline(), ANA, "a").await;
        assert!(!seen(&cx));
    }

    #[test]
    fn stickers_do_not_open() {
        let (cx, _) = with_media("Sticker");
        assert!(!ask(&cx, AfterDownload::Open));
    }
}
