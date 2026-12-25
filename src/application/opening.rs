//! Opening and playing the files of the messages, downloading them first if needed.

use super::AppState;
use super::ports::Player;
use crate::domain::{Media, MediaKind};
use std::collections::HashMap;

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

#[derive(Default)]
pub struct Opening {
    /// What the user asked to do with a message (by id) once its file is downloaded.
    after_download: HashMap<String, AfterDownload>,
    /// Downloaded files the app has to open.
    ready: Vec<FileToOpen>,
}

impl Opening {
    /// The file of this message will not come.
    pub fn forget(&mut self, id: &str) {
        self.after_download.remove(id);
    }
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
        st.opening.after_download.insert(id.to_string(), what);
        downloaded(st, player, chat, id);
        return false;
    }
    if st.transfers.is_in_progress(id) {
        return false;
    }
    st.transfers.forget_failure(id);
    st.opening.after_download.insert(id.to_string(), what);
    true
}

/// The file of a message is here: do what the user asked for, if anything.
pub fn downloaded(st: &mut AppState, player: &dyn Player, chat: &str, id: &str) {
    let Some(what) = st.opening.after_download.remove(id) else {
        return;
    };
    let Some(media) = media(st, chat, id) else {
        return;
    };
    let (kind, Some(path)) = (media.kind, media.local.clone()) else {
        return;
    };
    match what {
        AfterDownload::Play { from } => player.play(id, &path, from),
        AfterDownload::Open => st.opening.ready.push(FileToOpen {
            chat: chat.to_string(),
            path,
            kind,
        }),
    }
}

/// Whether a message that is now on screen has to be downloaded without waiting for a click.
pub fn downloads_when_seen(st: &AppState, chat: &str, id: &str) -> bool {
    media(st, chat, id).is_some_and(|m| m.is_picture() && m.local.is_none())
        && !st.transfers.is_in_progress(id)
        && !st.transfers.has_failed(id)
}

/// The files to open in `chat`, once. The ones of other chats wait until the user goes back.
pub fn take_files(st: &mut AppState, chat: &str) -> Vec<FileToOpen> {
    let ready = &mut st.opening.ready;
    ready.extract_if(.., |f| f.chat == chat).collect()
}

fn media<'a>(st: &'a AppState, chat: &str, id: &str) -> Option<&'a Media> {
    st.data.message(chat, id)?.media.as_ref()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::commands::Context;
    use crate::application::media::download;
    use crate::testing::{self, ANA, FakeChannel, FakePlayer, context_with};
    use std::sync::Arc;

    const PLAY: AfterDownload = AfterDownload::Play { from: 0.5 };

    /// A chat with Ana whose message "a" has media of this kind.
    fn with_media(kind: MediaKind) -> (Context, Arc<FakePlayer>) {
        let player = Arc::new(FakePlayer::default());
        let cx = context_with(player.clone());
        cx.state()
            .data
            .push_message(ANA, testing::with_media("a", kind), false);
        (cx, player)
    }

    fn ask(cx: &Context, what: AfterDownload) -> bool {
        let mut st = cx.state();
        request(&mut st, cx.tools.player.as_ref(), ANA, "a", what)
    }

    fn files(cx: &Context, chat: &str) -> Vec<String> {
        let files = take_files(&mut cx.state(), chat);
        files.into_iter().map(|f| f.path).collect()
    }

    #[tokio::test]
    async fn audio_plays_when_its_download_ends() {
        let (cx, player) = with_media(MediaKind::Voice);
        assert!(ask(&cx, PLAY));
        assert!(player.orders().is_empty());
        download(&cx, &FakeChannel::default(), ANA, "a").await;
        assert_eq!(player.orders(), ["a /files/a 0.5"]);
        // It is here now, so it plays at once.
        assert!(!ask(&cx, PLAY));
        assert_eq!(player.orders().len(), 2);
    }

    #[tokio::test]
    async fn a_document_opens_once_and_only_in_its_chat() {
        let (cx, _) = with_media(MediaKind::Document);
        assert!(ask(&cx, AfterDownload::Open));
        download(&cx, &FakeChannel::default(), ANA, "a").await;
        assert!(files(&cx, "other").is_empty());
        assert_eq!(files(&cx, ANA), ["/files/a"]);
        assert!(files(&cx, ANA).is_empty());
    }

    #[tokio::test]
    async fn nothing_opens_after_a_failed_download() {
        let (cx, _) = with_media(MediaKind::Document);
        ask(&cx, AfterDownload::Open);
        download(&cx, &FakeChannel::offline(), ANA, "a").await;
        // Downloaded later for another reason: the old click is forgotten.
        download(&cx, &FakeChannel::default(), ANA, "a").await;
        assert!(files(&cx, ANA).is_empty());
    }

    #[tokio::test]
    async fn only_pictures_download_when_seen_and_not_again_after_failing() {
        let seen = |cx: &Context| downloads_when_seen(&cx.state(), ANA, "a");
        assert!(!seen(&with_media(MediaKind::Video).0));
        assert!(seen(&with_media(MediaKind::Sticker).0));
        let (cx, _) = with_media(MediaKind::Image);
        assert!(seen(&cx));
        download(&cx, &FakeChannel::offline(), ANA, "a").await;
        assert!(!seen(&cx));
    }

    #[test]
    fn stickers_do_not_open() {
        let (cx, _) = with_media(MediaKind::Sticker);
        assert!(!ask(&cx, AfterDownload::Open));
    }
}
