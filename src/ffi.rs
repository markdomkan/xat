//! What the apps use, through UniFFI. They pull what they show (`chats`, `messages`, …) and the
//! core calls `CoreListener::on_change` whenever something changed. Each module has what the apps
//! see of a subject: its types and its functions.

mod accounts;
mod chats;
mod composer;
mod filters;
mod links;
mod media;
mod messages;
mod news;
mod notifications;
mod playback;
mod reactions;
mod setup;
mod voice;

use crate::application::accounts::{Account, Accounts};
use crate::application::commands::Notify;
use crate::application::ports::{Player, Transcriber};
use crate::application::voice_notes::VoiceNotes;
use crate::news::News;
use std::sync::Arc;

#[uniffi::export(callback_interface)]
pub trait CoreListener: Send + Sync {
    /// Something changed; refresh whatever is on screen. Called from a background thread.
    fn on_change(&self);
}

/// The identifiers of chats and people that the core gives are to be passed back as they are:
/// they also say which account they are from.
#[derive(uniffi::Object)]
pub struct Core {
    accounts: Accounts,
    transcriber: Option<Arc<dyn Transcriber>>,
    player: Arc<dyn Player>,
    voice: VoiceNotes,
    notify: Notify,
    news: Arc<News>,
}

impl Core {
    /// The account of a chat or a person, and their id in its channel.
    fn find<'a>(&'a self, id: &'a str) -> Option<(&'a Account, &'a str)> {
        self.accounts.find(id)
    }
}

#[uniffi::export]
impl Core {
    #[uniffi::constructor]
    pub fn new(listener: Box<dyn CoreListener>) -> Arc<Self> {
        let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn"))
            .try_init();
        let listener: Arc<dyn CoreListener> = Arc::from(listener);
        let notify: Notify = Arc::new(move || listener.on_change());
        // Before the accounts start: they create the files that say Xat has been used.
        let news = Arc::new(setup::news());
        setup::look_for_news(news.clone(), notify.clone());
        setup::start(notify, setup::chosen(), news)
    }

    /// Version of Xat, the same in both apps.
    pub fn version(&self) -> String {
        env!("CARGO_PKG_VERSION").to_string()
    }

    pub fn save(&self) {
        for account in self.accounts.iter() {
            account.state().save();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::accounts::{CoreStatus, LoginStep};
    use super::chats::header;
    use super::messages::quote_item;
    use super::reactions::{ReactionItem, reaction_items};
    use super::setup::{Setup, simulated, start};
    use super::*;
    use crate::adapters::storage::Folder;
    use crate::adapters::whatsapp;
    use crate::application::ports::Features;
    use crate::application::{AppState, Status};
    use crate::domain::{MediaKind, Message, Quote, person_color};
    use crate::testing::{
        ANA, BERTA, FakeNotes, FakeSeenVersion, GROUP, ME, message, quote, reaction, state,
    };
    use std::time::Duration;

    /// Two channels with the same people in them.
    fn two_accounts() -> (tempfile::TempDir, Arc<Core>) {
        let dir = tempfile::tempdir().unwrap();
        let setup = |channel| Setup {
            channel,
            folder: Folder::new(dir.path().join(channel)),
            ..simulated()
        };
        let core = start(Arc::new(|| {}), vec![setup("one"), setup("two")], no_news());
        until(|| core.chats(String::new(), None).len() == 4);
        (dir, core)
    }

    fn no_news() -> Arc<News> {
        let notes = Arc::new(FakeNotes::unreachable());
        let seen = Arc::new(FakeSeenVersion::new(None));
        Arc::new(News::new(notes, seen, "1.0.0", false))
    }

    fn until(done: impl Fn() -> bool) {
        for _ in 0..500 {
            if done() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("not in time");
    }

    #[test]
    fn a_message_goes_to_the_account_of_its_chat() {
        let (_dir, core) = two_accounts();
        core.send_text("two/ana".into(), "hi".into(), vec![], None, false);
        until(|| core.messages("two/ana".into()).len() == 3);
        assert_eq!(core.messages("one/ana".into()).len(), 1);
        assert_eq!(core.chats("ana".into(), None).len(), 2);
        assert!(core.messages("three/ana".into()).is_empty());
        assert_eq!(core.channel_of("two/ana".into()), Some("two".into()));
        assert_eq!(core.channel_of("three/ana".into()), None);
    }

    #[test]
    fn a_chat_only_offers_what_its_channel_has() {
        let offers = |features| {
            let setup = Setup {
                features,
                ..simulated()
            };
            let core = start(Arc::new(|| {}), vec![setup], no_news());
            let ana = "simulated/ana".to_string();
            until(|| core.messages(ana.clone()).len() == 1);
            core.send_text(ana.clone(), "hi".into(), vec![], None, false);
            let ours = || {
                let messages = core.messages(ana.clone());
                messages.into_iter().find(|m| m.from_me && m.can_reply)
            };
            until(|| ours().is_some());
            let (header, ours) = (core.chat_header(ana.clone()), ours().unwrap());
            [
                header.can_attach,
                ours.can_edit,
                ours.can_delete_for_everyone,
                ours.can_react,
            ]
        };
        assert_eq!(offers(Features::default()), [false; 4]);
        assert_eq!(offers(whatsapp::FEATURES), [true; 4]);
        let edits = Features {
            edit_window: Some(Duration::from_secs(60)),
            ..Features::default()
        };
        assert_eq!(offers(edits), [false, true, false, false]);
    }

    #[test]
    fn a_chat_starts_only_where_the_user_has_an_account_for_it() {
        let can_start = |new_chats| {
            let features = Features {
                new_chats,
                ..Features::default()
            };
            let setup = Setup {
                features,
                ..simulated()
            };
            let core = start(Arc::new(|| {}), vec![setup], no_news());
            until(|| !core.chats(String::new(), None).is_empty());
            let linked = core.can_start_chats();
            core.log_out("simulated".into());
            until(|| core.accounts.present().next().is_none());
            (linked, core.can_start_chats())
        };
        assert_eq!(can_start(true), (true, false));
        assert_eq!(can_start(false), (false, false));
    }

    #[test]
    fn only_one_chat_is_open_in_all_the_accounts() {
        let (_dir, core) = two_accounts();
        core.set_foreground(true);
        core.open_chat("one/ana".into());
        core.open_chat("two/ana".into());
        let follows = |i: usize| core.accounts.0[i].state().contact_to_follow();
        assert_eq!((follows(0), follows(1)), (None, Some("ana".into())));
        let unread = |id: &str| {
            let chats = core.chats(String::new(), None);
            chats.iter().find(|c| c.id == id).unwrap().unread
        };
        assert_eq!((unread("one/ana"), unread("two/ana")), (0, 0));
        assert_eq!(unread("one/group-dinner"), 1);
    }

    #[test]
    fn logging_out_of_one_account_leaves_the_others() {
        let (_dir, core) = two_accounts();
        for chat in ["one/ana", "two/ana"] {
            core.send_text(chat.into(), "hi".into(), vec![], None, false);
            until(|| core.messages(chat.into()).len() == 3);
        }
        core.log_out("one".into());
        let statuses = || core.accounts().into_iter().map(|a| a.status);
        let unlinked = CoreStatus::Unlinked { by_service: false };
        until(|| statuses().eq([unlinked.clone(), CoreStatus::Connected]));
        assert!(core.messages("one/ana".into()).is_empty());
        assert_eq!(core.messages("two/ana".into()).len(), 3);

        // And it can be linked again.
        core.link("one".into());
        until(|| core.messages("one/ana".into()).len() == 1);
        assert!(statuses().all(|status| status == CoreStatus::Connected));
    }

    #[test]
    fn linking_can_be_cancelled_before_the_code_is_scanned() {
        let (_dir, core) = two_accounts();
        let status = || core.accounts()[0].status.clone();
        let unlinked = CoreStatus::Unlinked { by_service: false };
        core.log_out("one".into());
        until(|| status() == unlinked);
        core.link("one".into());
        until(|| {
            matches!(
                status(),
                CoreStatus::Linking {
                    step: LoginStep::Scan { .. }
                }
            )
        });
        core.cancel_linking("one".into());
        until(|| status() == unlinked);
    }

    #[test]
    fn the_chats_can_be_filtered_by_channel() {
        let (_dir, core) = two_accounts();
        let unread_chats = |core: &Core| {
            let filters = core.channel_filters().into_iter();
            filters
                .map(|f| (f.channel, f.unread_chats))
                .collect::<Vec<_>>()
        };
        let (one, two) = (Some("one".to_string()), Some("two".to_string()));
        assert_eq!(unread_chats(&core), [(None, 4), (one, 2), (two.clone(), 2)]);
        let ids = |query: &str, channel: &Option<String>| {
            let chats = core.chats(query.into(), channel.clone()).into_iter();
            chats.map(|chat| chat.id).collect::<Vec<_>>()
        };
        assert_eq!(ids("ana", &None).len(), 2);
        assert_eq!(ids("ana", &two), ["two/ana"]);
        // Together they say which channel they are from. Alone there is no doubt.
        let marked = |channel| {
            let chats = core.chats(String::new(), channel);
            chats.iter().filter(|chat| chat.mark.is_some()).count()
        };
        assert_eq!((marked(None), marked(two)), (4, 0));

        core.log_out("one".into());
        until(|| core.channel_filters().is_empty());
        assert_eq!(marked(None), 0);
        assert_eq!(core.unread_chats(), 2);
        assert!(core.has_unread("two/ana".into()) && !core.has_unread("one/ana".into()));
    }

    #[test]
    fn the_header_shows_online_in_place_of_the_number() {
        let mut st = state();
        st.status = Status::Connected;
        st.set_foreground(true);
        st.open_chat(Some(ANA));
        let subtitle = |st: &AppState| header(st, Features::default(), ANA).subtitle;
        // Without a name, the number is already the title.
        assert_eq!(subtitle(&st), "");
        st.set_contact_online(ANA, true);
        assert_eq!(subtitle(&st), "Online");
        st.data.set_name(ANA, "Ana", true);
        assert_eq!(subtitle(&st), "Online");
        st.set_contact_online(ANA, false);
        assert_eq!(subtitle(&st), "+34600000001");
        assert_eq!(header(&st, Features::default(), GROUP).subtitle, "Group");
    }

    #[test]
    fn quotes_name_their_author() {
        let mut st = state();
        st.data.people.me = vec![ME.into()];
        st.data.set_name(ANA, "Ana", true);

        let mine = quote_item(&st, GROUP, &quote(ME, "hi"));
        assert!(mine.from_me && mine.sender_name == "You");
        let known = quote_item(&st, GROUP, &quote(ANA, "hi"));
        assert_eq!(
            (known.sender_name.as_str(), known.sender_color),
            ("Ana", person_color(ANA))
        );
        let unknown = quote_item(&st, GROUP, &quote(BERTA, "hi"));
        assert_eq!(unknown.sender_name, "+34600000002");
    }

    #[test]
    fn reactions_name_their_people() {
        let mut st = state();
        st.data.set_name(ANA, "Ana", true);
        let message = Message {
            reactions: vec![
                reaction(None, "👍", 1),
                reaction(Some(ANA), "👍", 2),
                reaction(Some(BERTA), "🙏", 3),
            ],
            ..message("a", 1)
        };
        let item = |emoji: &str, mine, names: &[&str]| ReactionItem {
            emoji: emoji.into(),
            mine,
            names: names.iter().copied().map(String::from).collect(),
        };
        assert_eq!(
            reaction_items(&st, &message),
            [
                item("👍", true, &["You", "Ana"]),
                item("🙏", false, &["+34600000002"])
            ]
        );
    }

    #[test]
    fn quoted_media_without_text_shows_a_label() {
        let q = Quote {
            kind: Some(MediaKind::Image),
            ..quote(ANA, "")
        };
        assert_eq!(quote_item(&state(), ANA, &q).text, "📷 Photo");
    }
}
