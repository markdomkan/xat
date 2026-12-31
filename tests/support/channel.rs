//! A channel that only writes down what it is asked for.

use crate::application::ports::*;
use crate::domain::Media;
use async_trait::async_trait;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// Writes down what it is asked for. Media whose `source` is "expired" has to be uploaded again.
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
        format!(" > {} of {}", r.id, r.sender.as_deref().unwrap_or("?"))
    })
}

impl Login for FakeChannel {
    fn start(&self) {
        let _ = self.call("log in".into());
    }

    fn submit(&self, answers: Vec<String>) {
        let _ = self.call(format!("submit {}", answers.join(", ")));
    }

    fn cancel(&self) {
        let _ = self.call("cancel the login".into());
    }

    fn log_out(&self) {
        let _ = self.call("log out".into());
    }
}

#[async_trait]
impl Channel for FakeChannel {
    fn login(&self) -> &dyn Login {
        self
    }

    async fn send_text(
        &self,
        text: &OutgoingText<'_>,
        card: Option<&LinkCard>,
    ) -> Result<String, ChannelError> {
        let card = if card.is_some() { " + card" } else { "" };
        let extras = format!("{}{}", tagged(text.mentions), reply(text.reply_to));
        self.call(format!("text {}{card}{extras}", text.text))?;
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
        file: &OutgoingFile,
        caption: &OutgoingText<'_>,
    ) -> Result<SentMedia, ChannelError> {
        self.call(format!(
            "media {}{}",
            file.file_name,
            reply(caption.reply_to)
        ))?;
        Ok(SentMedia {
            id: self.sent(),
            source: "uploaded".into(),
        })
    }

    async fn download(&self, media: &Media) -> Result<Vec<u8>, DownloadError> {
        self.call(format!("download {}", media.source))
            .map_err(|e| DownloadError::Failed(e.to_string()))?;
        if media.source == "expired" {
            return Err(DownloadError::Expired("403".into()));
        }
        Ok(vec![1])
    }

    async fn reupload(&self, expired: &ExpiredMedia<'_>) -> Result<Media, ChannelError> {
        self.call(format!("reupload {}", expired.message.id))?;
        Ok(Media {
            source: "good".into(),
            ..expired.media.clone()
        })
    }
}

#[async_trait]
impl Edits for FakeChannel {
    async fn edit(&self, id: &str, text: &OutgoingText<'_>) -> Result<(), ChannelError> {
        self.call(format!("edit {id} {}{}", text.text, tagged(text.mentions)))
    }
}

#[async_trait]
impl Deletions for FakeChannel {
    async fn delete_for_everyone(&self, _chat: &str, id: &str) -> Result<(), ChannelError> {
        self.call(format!("delete for everyone {id}"))
    }

    async fn delete_for_me(&self, message: &MessageRef) -> Result<(), ChannelError> {
        self.call(format!("delete for me {}", message.id))
    }
}

#[async_trait]
impl Reactions for FakeChannel {
    async fn react(&self, message: &MessageRef, emoji: &str) -> Result<(), ChannelError> {
        let who = message.sender.as_deref().unwrap_or("-");
        self.call(format!("react {} of {who} {emoji:?}", message.id))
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
    async fn request_history(&self, before: &MessageRef, count: u32) -> Result<(), ChannelError> {
        self.call(format!("history {count} before {}", before.id))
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

    async fn set_following(&self, id: &str, following: bool) -> Result<(), ChannelError> {
        let what = if following { "follow" } else { "unfollow" };
        self.call(format!("{what} {id}"))
    }
}

#[async_trait]
impl Pictures for FakeChannel {
    async fn profile_picture(&self, id: &str) -> Result<Option<Vec<u8>>, ChannelError> {
        self.call(format!("picture {id}"))?;
        Ok(Some(vec![1]))
    }
}
