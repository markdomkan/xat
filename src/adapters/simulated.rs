//! A channel with invented people and no network, to try Xat without an account. It has the
//! features it is given, so the apps can be seen with any combination of them. Nothing is saved.
//! Only in development builds.

use super::storage::{Folder, data_dir};
use crate::application::commands::{self, Command, Context};
use crate::application::incoming::Incoming;
use crate::application::ports::{
    Attachments, Channel, ChannelError, Deletions, DownloadError, Edits, ExpiredMedia, Features,
    Fetched, History, HistoryAnchor, Outgoing, Pictures, Presence, ReactionTarget, Reactions,
    ReadReceipts, ReplyTo, SentMedia,
};
use crate::domain::{Ids, Kind, Media, Msg, Reaction};
use async_trait::async_trait;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

const ME: &str = "me";
const ANA: &str = "ana";
const JOAN: &str = "joan";
const GROUP: &str = "group-dinner";

pub struct SimulatedIds;

impl Ids for SimulatedIds {
    fn kind(&self, id: &str) -> Kind {
        match id.starts_with("group-") {
            true => Kind::Group,
            false => Kind::Person,
        }
    }
}

/// Everyone answers what they are sent.
pub struct Simulated {
    cx: Context,
    features: HashSet<String>,
    last_id: AtomicUsize,
    uploads: Mutex<HashMap<String, Vec<u8>>>,
}

pub const NAME: &str = "simulated";

pub fn folder() -> Folder {
    Folder::new(data_dir().join(NAME))
}

/// `XAT_SIMULATED` has the names of the methods of `Channel` for its features, separated by commas.
fn chosen() -> HashSet<String> {
    parse(&std::env::var("XAT_SIMULATED").unwrap_or_default())
}

fn parse(features: &str) -> HashSet<String> {
    features.split(',').map(|f| f.trim().to_string()).collect()
}

pub fn features() -> Features {
    let chosen = chosen();
    Features {
        attachments: chosen.contains("attachments"),
        edits: chosen.contains("edits"),
        deletions: chosen.contains("deletions"),
        reactions: chosen.contains("reactions"),
    }
}

pub fn spawn(cx: Context) -> mpsc::UnboundedSender<Command> {
    let (tx, mut rx) = mpsc::unbounded_channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
        runtime.block_on(async {
            let channel = Arc::new(Simulated::connect(cx.clone(), chosen()));
            while let Some(command) = rx.recv().await {
                let (cx, channel) = (cx.clone(), channel.clone());
                tokio::spawn(async move { commands::run(&cx, &*channel, command).await });
            }
        });
    });
    tx
}

impl Simulated {
    pub fn connect(cx: Context, features: HashSet<String>) -> Self {
        let channel = Self {
            cx,
            features,
            last_id: AtomicUsize::new(0),
            uploads: Mutex::default(),
        };
        channel.start();
        channel
    }

    fn start(&self) {
        let name = |id: &str, name: &str| Incoming::ContactName {
            id: id.into(),
            name: name.into(),
        };
        self.cx.receive(vec![
            Incoming::Connected {
                me: vec![ME.into()],
            },
            name(ANA, "Ana"),
            name(JOAN, "Joan"),
            Incoming::Group {
                id: GROUP.into(),
                name: Some("Dinner".into()),
                members: vec![ME.into(), ANA.into(), JOAN.into()],
            },
            self.message(ANA, ANA, "Hello! I am not real."),
            self.message(GROUP, JOAN, "Who comes to dinner?"),
        ]);
    }

    fn has(&self, feature: &str) -> bool {
        self.features.contains(feature)
    }

    fn new_id(&self) -> String {
        format!("simulated-{}", self.last_id.fetch_add(1, Ordering::Relaxed))
    }

    fn message(&self, chat: &str, sender: &str, text: &str) -> Incoming {
        Incoming::Message {
            chat: chat.into(),
            msg: self.written(sender, text, chrono::Utc::now().timestamp()),
            late: false,
        }
    }

    fn written(&self, sender: &str, text: &str, ts: i64) -> Msg {
        Msg {
            id: self.new_id(),
            from_me: false,
            sender_jid: Some(sender.into()),
            sender: None,
            text: text.into(),
            mentions: Vec::new(),
            ts,
            media: None,
            edited: false,
            deleted: false,
            waiting: false,
            quote: None,
            link: None,
            reactions: Vec::new(),
        }
    }

    fn answer(&self, chat: &str, text: &str) {
        self.cx
            .receive(vec![self.message(chat, who_answers(chat), text)]);
    }
}

fn who_answers(chat: &str) -> &str {
    match SimulatedIds.kind(chat) {
        Kind::Group => ANA,
        _ => chat,
    }
}

#[async_trait]
impl Channel for Simulated {
    /// The next account is linked at once.
    async fn log_out(&self) {
        self.cx.receive(vec![Incoming::LoggedOut]);
        self.start();
    }

    async fn send_text(
        &self,
        chat: &str,
        text: &str,
        _mentions: &[String],
        _reply_to: Option<&ReplyTo>,
        _card: Option<&Fetched>,
    ) -> Result<String, ChannelError> {
        let id = self.new_id();
        self.answer(chat, &format!("You said: {text}"));
        Ok(id)
    }

    fn attachments(&self) -> Option<&dyn Attachments> {
        self.has("attachments").then_some(self)
    }

    fn edits(&self) -> Option<&dyn Edits> {
        self.has("edits").then_some(self)
    }

    fn deletions(&self) -> Option<&dyn Deletions> {
        self.has("deletions").then_some(self)
    }

    fn reactions(&self) -> Option<&dyn Reactions> {
        self.has("reactions").then_some(self)
    }

    fn read_receipts(&self) -> Option<&dyn ReadReceipts> {
        self.has("read_receipts").then_some(self)
    }

    fn history(&self) -> Option<&dyn History> {
        self.has("history").then_some(self)
    }

    fn presence(&self) -> Option<&dyn Presence> {
        self.has("presence").then_some(self)
    }

    fn pictures(&self) -> Option<&dyn Pictures> {
        self.has("pictures").then_some(self)
    }
}

#[async_trait]
impl Attachments for Simulated {
    async fn send_media(
        &self,
        chat: &str,
        file: &Outgoing,
        _caption: &str,
        _mentions: &[String],
        _reply_to: Option<&ReplyTo>,
    ) -> Result<SentMedia, ChannelError> {
        let id = self.new_id();
        let mut uploads = self.uploads.lock().unwrap();
        uploads.insert(id.clone(), file.data.clone());
        self.answer(chat, "I got your file.");
        Ok(SentMedia {
            proto: id.clone(),
            id,
        })
    }

    async fn download(&self, media: &Media) -> Result<Vec<u8>, DownloadError> {
        let uploads = self.uploads.lock().unwrap();
        let data = uploads.get(&media.proto).cloned();
        data.ok_or_else(|| DownloadError::Failed("no such file".into()))
    }

    async fn reupload(&self, _expired: &ExpiredMedia<'_>) -> Result<Media, ChannelError> {
        Err(ChannelError("nothing expires here".into()))
    }
}

#[async_trait]
impl Edits for Simulated {
    async fn edit(
        &self,
        _chat: &str,
        _id: &str,
        _text: &str,
        _mentions: &[String],
    ) -> Result<(), ChannelError> {
        Ok(())
    }
}

#[async_trait]
impl Deletions for Simulated {
    async fn delete_for_everyone(&self, _chat: &str, _id: &str) -> Result<(), ChannelError> {
        Ok(())
    }

    async fn delete_for_me(
        &self,
        _chat: &str,
        _id: &str,
        _from_me: bool,
        _sender: Option<&str>,
        _ts: i64,
    ) -> Result<(), ChannelError> {
        Ok(())
    }
}

#[async_trait]
impl Reactions for Simulated {
    /// They react with the same emoji.
    async fn react(&self, target: &ReactionTarget, emoji: &str) -> Result<(), ChannelError> {
        self.cx.receive(vec![Incoming::Reacted {
            chat: target.chat.clone(),
            id: target.id.clone(),
            reaction: Reaction {
                sender_jid: Some(who_answers(&target.chat).into()),
                emoji: emoji.into(),
                ts: chrono::Utc::now().timestamp_millis(),
            },
        }]);
        Ok(())
    }
}

#[async_trait]
impl ReadReceipts for Simulated {
    async fn mark_read(
        &self,
        _chat: &str,
        _sender: Option<&str>,
        _ids: &[String],
    ) -> Result<(), ChannelError> {
        Ok(())
    }
}

#[async_trait]
impl History for Simulated {
    async fn request_history(
        &self,
        chat: &str,
        anchor: &HistoryAnchor,
        count: i32,
    ) -> Result<(), ChannelError> {
        let old = (1..=count).map(|n| Incoming::OldMessage {
            chat: chat.into(),
            msg: self.written(
                who_answers(chat),
                &format!("Old message {n}"),
                anchor.ts - i64::from(n) * 60,
            ),
        });
        self.cx.receive(old.collect());
        Ok(())
    }
}

#[async_trait]
impl Presence for Simulated {
    async fn set_online(&self, _online: bool) -> Result<(), ChannelError> {
        Ok(())
    }

    /// Everyone is always online.
    async fn set_following(&self, jid: &str, following: bool) -> Result<(), ChannelError> {
        if following {
            let id = jid.into();
            self.cx.receive(vec![Incoming::Online { id, online: true }]);
        }
        Ok(())
    }
}

#[async_trait]
impl Pictures for Simulated {
    /// A plain colour for each person, and nothing for the groups.
    async fn profile_picture(&self, jid: &str) -> Result<Option<Vec<u8>>, ChannelError> {
        if SimulatedIds.kind(jid) == Kind::Group {
            return Ok(None);
        }
        let shade = jid.bytes().fold(0, u8::wrapping_add);
        let picture = image::RgbImage::from_pixel(96, 96, image::Rgb([shade, 120, 200]));
        let mut jpeg = std::io::Cursor::new(Vec::new());
        picture
            .write_to(&mut jpeg, image::ImageFormat::Jpeg)
            .map_err(|e| ChannelError(e.to_string()))?;
        Ok(Some(jpeg.into_inner()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::{contract, fakes};

    const FEATURES: [&str; 8] = [
        "attachments",
        "edits",
        "deletions",
        "reactions",
        "read_receipts",
        "history",
        "presence",
        "pictures",
    ];

    async fn check(features: &str) {
        let cx = fakes::context();
        cx.state.lock().unwrap().data.ids = &SimulatedIds;
        let channel = Simulated::connect(cx.clone(), parse(features));
        for chat in [ANA, GROUP] {
            contract::check(&cx, &channel, chat).await;
        }
    }

    #[tokio::test]
    async fn keeps_the_contract_with_any_features() {
        check("").await;
        check(&FEATURES.join(",")).await;
        for (i, feature) in FEATURES.iter().enumerate() {
            check(feature).await;
            let mut others = FEATURES.to_vec();
            others.remove(i);
            check(&others.join(",")).await;
        }
    }

    #[tokio::test]
    async fn has_only_the_features_it_is_given() {
        let channel = Simulated::connect(fakes::context(), parse("edits, history"));
        assert!(channel.edits().is_some() && channel.history().is_some());
        assert!(channel.reactions().is_none() && channel.attachments().is_none());
    }

    #[tokio::test]
    async fn logging_out_starts_again() {
        let cx = fakes::context();
        let channel = Simulated::connect(cx.clone(), HashSet::new());
        channel.send_text(ANA, "hi", &[], None, None).await.unwrap();
        commands::run(&cx, &channel, Command::LogOut).await;
        let st = cx.state.lock().unwrap();
        assert_eq!(st.status, crate::application::Status::Connected);
        assert_eq!(st.data.chats[ANA].messages.len(), 1);
    }
}
