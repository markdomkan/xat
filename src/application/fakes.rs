//! Stand-ins for the adapters, for the tests of the commands.

use super::AppState;
use super::commands::Context;
use super::ports::*;
use crate::adapters::whatsapp::WhatsAppIds;
use crate::domain::{Chats, Media};
use async_trait::async_trait;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Empty chats of a channel that has groups and phone numbers.
pub fn chats() -> Chats {
    Chats {
        ids: &WhatsAppIds,
        ..Default::default()
    }
}

pub fn state() -> AppState {
    let mut state = AppState::default();
    state.data = chats();
    state
}

pub fn context() -> Context {
    context_with(Arc::default())
}

pub fn context_with(player: Arc<FakePlayer>) -> Context {
    let repaint = Arc::new(|| {});
    Context::new(
        Arc::new(Mutex::new(state())),
        Arc::new(FakeLinks),
        Arc::new(FakeFiles),
        player,
        Some(Arc::new(FakeTranscriber)),
        repaint,
    )
}

/// Writes down what it is asked for. Media whose `proto` is "expired" has to be uploaded again.
#[derive(Default)]
pub struct FakeChannel {
    offline: bool,
    calls: Mutex<Vec<String>>,
    /// What others see.
    pub online: AtomicBool,
}

impl FakeChannel {
    /// Every request fails.
    pub fn offline() -> Self {
        Self {
            offline: true,
            ..Default::default()
        }
    }

    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    fn call(&self, what: String) -> Result<(), ChannelError> {
        self.calls.lock().unwrap().push(what);
        if self.offline {
            return Err(ChannelError("offline".into()));
        }
        Ok(())
    }

    fn sent(&self) -> String {
        format!("sent-{}", self.calls().len())
    }
}

fn tagged(mentions: &[String]) -> String {
    if mentions.is_empty() {
        return String::new();
    }
    format!(" @ {}", mentions.join(","))
}

fn reply(to: Option<&ReplyTo>) -> String {
    to.map_or(String::new(), |r| {
        format!(" > {} of {}", r.id, r.participant.as_deref().unwrap_or("?"))
    })
}

#[async_trait]
impl Channel for FakeChannel {
    async fn log_out(&self) {
        let _ = self.call("log out".to_string());
    }

    async fn send_text(
        &self,
        _chat: &str,
        text: &str,
        mentions: &[String],
        reply_to: Option<&ReplyTo>,
        card: Option<&Fetched>,
    ) -> Result<String, ChannelError> {
        let card = if card.is_some() { " + card" } else { "" };
        let to = tagged(mentions);
        self.call(format!("text {text}{card}{to}{}", reply(reply_to)))?;
        Ok(self.sent())
    }

    fn attachments(&self) -> Option<&dyn Attachments> {
        Some(self)
    }

    fn edits(&self) -> Option<&dyn Edits> {
        Some(self)
    }

    fn deletions(&self) -> Option<&dyn Deletions> {
        Some(self)
    }

    fn reactions(&self) -> Option<&dyn Reactions> {
        Some(self)
    }

    fn read_receipts(&self) -> Option<&dyn ReadReceipts> {
        Some(self)
    }

    fn history(&self) -> Option<&dyn History> {
        Some(self)
    }

    fn presence(&self) -> Option<&dyn Presence> {
        Some(self)
    }

    fn pictures(&self) -> Option<&dyn Pictures> {
        Some(self)
    }
}

#[async_trait]
impl Attachments for FakeChannel {
    async fn send_media(
        &self,
        _chat: &str,
        file: &Outgoing,
        _caption: &str,
        _mentions: &[String],
        reply_to: Option<&ReplyTo>,
    ) -> Result<SentMedia, ChannelError> {
        self.call(format!("media {}{}", file.file_name, reply(reply_to)))?;
        Ok(SentMedia {
            id: self.sent(),
            proto: "proto".into(),
        })
    }

    async fn download(&self, media: &Media) -> Result<Vec<u8>, DownloadError> {
        self.call(format!("download {}", media.proto))
            .map_err(|e| DownloadError::Failed(e.to_string()))?;
        if media.proto == "expired" {
            return Err(DownloadError::Expired("403".into()));
        }
        Ok(vec![1])
    }

    async fn reupload(&self, expired: &ExpiredMedia<'_>) -> Result<Media, ChannelError> {
        self.call(format!("reupload {}", expired.id))?;
        Ok(Media {
            proto: "good".into(),
            ..expired.media.clone()
        })
    }
}

#[async_trait]
impl Edits for FakeChannel {
    async fn edit(
        &self,
        _chat: &str,
        id: &str,
        text: &str,
        mentions: &[String],
    ) -> Result<(), ChannelError> {
        self.call(format!("edit {id} {text}{}", tagged(mentions)))
    }
}

#[async_trait]
impl Deletions for FakeChannel {
    async fn delete_for_everyone(&self, _chat: &str, id: &str) -> Result<(), ChannelError> {
        self.call(format!("delete for everyone {id}"))
    }

    async fn delete_for_me(
        &self,
        _chat: &str,
        id: &str,
        _from_me: bool,
        _sender: Option<&str>,
        _ts: i64,
    ) -> Result<(), ChannelError> {
        self.call(format!("delete for me {id}"))
    }
}

#[async_trait]
impl Reactions for FakeChannel {
    async fn react(&self, target: &ReactionTarget, emoji: &str) -> Result<(), ChannelError> {
        let who = target.participant.as_deref().unwrap_or("-");
        self.call(format!("react {} of {who} {emoji:?}", target.id))
    }
}

#[async_trait]
impl ReadReceipts for FakeChannel {
    async fn mark_read(
        &self,
        _chat: &str,
        sender: Option<&str>,
        ids: &[String],
    ) -> Result<(), ChannelError> {
        self.call(format!("read {} {}", sender.unwrap_or("-"), ids.join(",")))
    }
}

#[async_trait]
impl History for FakeChannel {
    async fn request_history(
        &self,
        _chat: &str,
        anchor: &HistoryAnchor,
        count: i32,
    ) -> Result<(), ChannelError> {
        self.call(format!("history {count} before {}", anchor.id))
    }
}

#[async_trait]
impl Presence for FakeChannel {
    async fn set_online(&self, online: bool) -> Result<(), ChannelError> {
        self.call(if online { "online" } else { "offline" }.into())?;
        // Give other requests the chance to overtake this one.
        tokio::task::yield_now().await;
        self.online.store(online, Ordering::Relaxed);
        Ok(())
    }

    async fn set_following(&self, jid: &str, following: bool) -> Result<(), ChannelError> {
        let what = if following { "follow" } else { "unfollow" };
        self.call(format!("{what} {jid}"))
    }
}

#[async_trait]
impl Pictures for FakeChannel {
    async fn profile_picture(&self, jid: &str) -> Result<Option<Vec<u8>>, ChannelError> {
        self.call(format!("picture {jid}"))?;
        Ok(Some(vec![1]))
    }
}

/// Writes down what it plays.
#[derive(Default)]
pub struct FakePlayer(pub Mutex<Vec<String>>);

impl Player for FakePlayer {
    fn play(&self, id: &str, path: &str, from: f32) {
        self.0.lock().unwrap().push(format!("{id} {path} {from}"));
    }
}

struct FakeTranscriber;

impl Transcriber for FakeTranscriber {
    fn first_download(&self) -> Option<u64> {
        None
    }

    fn transcribe(
        &self,
        audio: &str,
        _: &dyn Fn(TranscriptionStep),
    ) -> Result<String, TranscriptionError> {
        Ok(format!("said in {audio}"))
    }
}

struct FakeLinks;

impl LinkPreviews for FakeLinks {
    fn fetch(&self, link: &str) -> Result<Fetched, PreviewError> {
        Ok(Fetched {
            matched: link.into(),
            title: "Title".into(),
            description: String::new(),
            thumb: None,
            hq: None,
            thumb_path: None,
            wide: false,
        })
    }
}

/// Nothing is written: the paths only say what would be kept. "old" has an old picture.
struct FakeFiles;

impl MediaFiles for FakeFiles {
    fn prepare(&self, _path: &Path) -> Result<Outgoing, FileError> {
        Err(FileError("not used".into()))
    }

    fn encode_voice(&self, _samples: &[f32], _rate: u32) -> Result<Outgoing, FileError> {
        Err(FileError("not used".into()))
    }

    fn save(&self, id: &str, _media: &Media, _data: &[u8]) -> Result<String, FileError> {
        Ok(format!("/files/{id}"))
    }

    fn save_thumbnail(&self, id: &str, _jpeg: &[u8]) -> Result<String, FileError> {
        Ok(format!("/thumbnails/{id}"))
    }

    fn picture(&self, jid: &str) -> SavedPicture {
        match jid {
            "old" => SavedPicture::Old("/pictures/old".into()),
            _ => SavedPicture::Unknown,
        }
    }

    fn save_picture(&self, jid: &str, jpeg: Option<&[u8]>) -> Result<Option<String>, FileError> {
        Ok(jpeg.map(|_| format!("/pictures/{jid}")))
    }

    fn forget_picture(&self, _jid: &str) {}
}
