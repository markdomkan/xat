//! A channel with invented people and no network, to try Xat without an account. It has the
//! features it is given, so the apps can be seen with any combination of them. Nothing is saved.
//! Only in development builds.

use super::storage::{Folder, data_dir};
use crate::application::accounts::Profile;
use crate::application::commands::{self, Command, Context};
use crate::application::connection::ConnectionEvent;
use crate::application::incoming::{Arrival, Group, Incoming};
use crate::application::ports::{
    Attachments, Channel, ChannelError, Deletions, DownloadError, Edits, ExpiredMedia, Features,
    History, LinkCard, MessageRef, OutgoingFile, OutgoingText, Pictures, Presence, Reactions,
    ReadReceipts, SentMedia,
};
use crate::domain::{Ids, Kind, Media, Message, Reaction};
use crate::texts::TextKey;
use async_trait::async_trait;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;

/// How long its code is on screen, as if someone scanned it then.
const SCANNED_AFTER: Duration = Duration::from_secs(3);
/// Here a message can always be changed.
const FOREVER: Duration = Duration::from_hours(100 * 365 * 24);

const ME: &str = "me";
const ANA: &str = "ana";
const JOAN: &str = "joan";
const GROUP: &str = "group-dinner";

pub struct SimulatedIds;

impl Ids for SimulatedIds {
    fn kind(&self, id: &str) -> Kind {
        if id.starts_with("group-") {
            Kind::Group
        } else {
            Kind::Person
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

/// To see how several channels look together.
pub const SECOND_NAME: &str = "simulated-2";
pub const SECOND_PROFILE: Profile = Profile {
    name: "Second",
    color: 0xE8_91_5B,
    ..PROFILE
};

pub const PROFILE: Profile = Profile {
    name: "Simulated",
    color: 0x7A_5A_F8,
    summary: TextKey::LinkWithPhone,
    link_steps: &[TextKey::LinkStepScan],
    log_out_warning: TextKey::LogOutWarning,
    log_out_offline: TextKey::LogOutOffline,
};

pub fn folder() -> Folder {
    Folder::new(data_dir().join(NAME))
}

/// `XAT_SIMULATED` has the names of the methods of `Channel` for its features, separated by commas.
fn chosen() -> HashSet<String> {
    parse(&std::env::var("XAT_SIMULATED").unwrap_or_default())
}

/// `XAT_SIMULATED_CHANNELS` is how many channels like this one there are.
pub fn channels() -> usize {
    let count = std::env::var("XAT_SIMULATED_CHANNELS").ok();
    count.and_then(|c| c.parse().ok()).unwrap_or(1)
}

fn parse(features: &str) -> HashSet<String> {
    features.split(',').map(|f| f.trim().to_string()).collect()
}

pub fn features() -> Features {
    let chosen = chosen();
    Features {
        attachments: chosen.contains("attachments"),
        reactions: chosen.contains("reactions"),
        edit_window: chosen.contains("edits").then_some(FOREVER),
        deletion_window: chosen.contains("deletions").then_some(FOREVER),
    }
}

pub fn spawn(cx: Context) -> mpsc::UnboundedSender<Command> {
    let (tx, mut rx) = mpsc::unbounded_channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
        runtime.block_on(async {
            let channel = Arc::new(Simulated::connect(cx.clone(), chosen()));
            let mut scan = tokio::spawn(async {});
            while let Some(command) = rx.recv().await {
                match command {
                    Command::Link => scan = tokio::spawn(channel.clone().pair()),
                    Command::CancelLinking => {
                        scan.abort();
                        channel.leave();
                    }
                    _ => {}
                }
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
            ConnectionEvent::Connected {
                me: vec![ME.into()],
            }
            .into(),
            name(ANA, "Ana"),
            name(JOAN, "Joan"),
            Incoming::Group(Group {
                id: GROUP.into(),
                name: Some("Dinner".into()),
                members: vec![ME.into(), ANA.into(), JOAN.into()],
            }),
            self.message(ANA, ANA, "Hello! I am not real."),
            self.message(GROUP, JOAN, "Who comes to dinner?"),
        ]);
    }

    /// Shows a code and links the account by itself.
    async fn pair(self: Arc<Self>) {
        let qr = ConnectionEvent::Qr {
            code: NAME.into(),
            lasts: SCANNED_AFTER,
        };
        self.cx.receive(vec![qr.into()]);
        tokio::time::sleep(SCANNED_AFTER).await;
        self.start();
    }

    fn leave(&self) {
        let unlinked = ConnectionEvent::Unlinked { by_service: false };
        self.cx.receive(vec![unlinked.into()]);
    }

    fn has(&self, feature: &str) -> bool {
        self.features.contains(feature)
    }

    fn new_id(&self) -> String {
        format!("simulated-{}", self.last_id.fetch_add(1, Ordering::Relaxed))
    }

    fn message(&self, chat: &str, sender: &str, text: &str) -> Incoming {
        Incoming::Message(Arrival {
            chat: chat.into(),
            message: self.written(sender, text, chrono::Utc::now().timestamp()),
            late: false,
        })
    }

    fn written(&self, sender: &str, text: &str, ts: i64) -> Message {
        Message {
            id: self.new_id(),
            sender_id: Some(sender.into()),
            text: text.into(),
            ts,
            ..Default::default()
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
    async fn log_out(&self) {
        self.cx.receive(vec![ConnectionEvent::LoggedOut.into()]);
        self.leave();
    }

    async fn send_text(
        &self,
        text: &OutgoingText<'_>,
        _card: Option<&LinkCard>,
    ) -> Result<String, ChannelError> {
        let id = self.new_id();
        self.answer(text.chat, &format!("You said: {}", text.text));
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
        file: &OutgoingFile,
        caption: &OutgoingText<'_>,
    ) -> Result<SentMedia, ChannelError> {
        let id = self.new_id();
        let mut uploads = self.uploads.lock().unwrap();
        uploads.insert(id.clone(), file.data.clone());
        self.answer(caption.chat, "I got your file.");
        Ok(SentMedia {
            source: id.clone(),
            id,
        })
    }

    async fn download(&self, media: &Media) -> Result<Vec<u8>, DownloadError> {
        let uploads = self.uploads.lock().unwrap();
        let data = uploads.get(&media.source).cloned();
        data.ok_or_else(|| DownloadError::Failed("no such file".into()))
    }

    async fn reupload(&self, _expired: &ExpiredMedia<'_>) -> Result<Media, ChannelError> {
        Err(ChannelError("nothing expires here".into()))
    }
}

#[async_trait]
impl Edits for Simulated {
    async fn edit(&self, _id: &str, _text: &OutgoingText<'_>) -> Result<(), ChannelError> {
        Ok(())
    }
}

#[async_trait]
impl Deletions for Simulated {
    async fn delete_for_everyone(&self, _chat: &str, _id: &str) -> Result<(), ChannelError> {
        Ok(())
    }

    async fn delete_for_me(&self, _message: &MessageRef) -> Result<(), ChannelError> {
        Ok(())
    }
}

#[async_trait]
impl Reactions for Simulated {
    /// They react with the same emoji.
    async fn react(&self, message: &MessageRef, emoji: &str) -> Result<(), ChannelError> {
        self.cx.receive(vec![Incoming::Reacted {
            chat: message.chat.clone(),
            id: message.id.clone(),
            reaction: Reaction {
                sender_id: Some(who_answers(&message.chat).into()),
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
    async fn request_history(&self, before: &MessageRef, count: u32) -> Result<(), ChannelError> {
        let old = |n: u32| {
            let text = format!("Old message {n}");
            let ts = before.ts - i64::from(n) * 60;
            Incoming::OldMessage {
                chat: before.chat.clone(),
                message: self.written(who_answers(&before.chat), &text, ts),
            }
        };
        self.cx.receive((1..=count).map(old).collect());
        Ok(())
    }
}

#[async_trait]
impl Presence for Simulated {
    async fn set_online(&self, _online: bool) -> Result<(), ChannelError> {
        Ok(())
    }

    /// Everyone is always online.
    async fn set_following(&self, person: &str, following: bool) -> Result<(), ChannelError> {
        if following {
            self.cx.receive(vec![Incoming::Online {
                id: person.into(),
                online: true,
            }]);
        }
        Ok(())
    }
}

#[async_trait]
impl Pictures for Simulated {
    /// A plain colour for each person, and nothing for the groups.
    async fn profile_picture(&self, id: &str) -> Result<Option<Vec<u8>>, ChannelError> {
        if SimulatedIds.kind(id) == Kind::Group {
            return Ok(None);
        }
        let shade = id.bytes().fold(0, u8::wrapping_add);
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
    use crate::application::Status;
    use crate::testing::{context, contract};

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
        let cx = context();
        cx.state().data.ids = &SimulatedIds;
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
        let channel = Simulated::connect(context(), parse("edits, history"));
        assert!(channel.edits().is_some() && channel.history().is_some());
        assert!(channel.reactions().is_none() && channel.attachments().is_none());
    }

    #[tokio::test]
    async fn logging_out_leaves_nothing() {
        let cx = context();
        let channel = Simulated::connect(cx.clone(), HashSet::new());
        let text = OutgoingText {
            chat: ANA,
            text: "hi",
            mentions: &[],
            reply_to: None,
        };
        channel.send_text(&text, None).await.unwrap();
        commands::run(&cx, &channel, Command::LogOut).await;
        let st = cx.state();
        assert_eq!(st.status, Status::Unlinked { by_service: false });
        assert!(st.data.chats.is_empty());
    }
}
