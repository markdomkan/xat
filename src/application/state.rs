//! What the apps show: the chats plus what only matters while Xat runs.

use super::commands::Shared;
use super::notifications::{self, Pending};
use super::opening::{AfterDownload, FileToOpen};
use super::ports::{ChatRepository, LoadError, TranscriptionStep};
use super::previews::Preview;
use crate::domain::{Chats, Ids, Kind, Reaction};
use crate::texts::{TextKey, localized, localized_with};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

const SAVE_EVERY: Duration = Duration::from_secs(3);
const MAX_EARLY_TIMES: usize = 32;
/// WhatsApp hands out six pairing codes: the first lasts what it says, and the other five 20
/// seconds each. They replace one another on screen, so the user only sees one deadline.
const LATER_QR_CODES: Duration = Duration::from_secs(5 * 20);

#[derive(Debug, Clone, Default, PartialEq)]
pub enum Status {
    #[default]
    Starting,
    /// Waiting for the user to scan this QR payload with their phone. `expires_at` is the
    /// Unix time, by this computer's clock, when no more codes will come.
    Qr {
        code: String,
        expires_at: i64,
    },
    /// Nobody scanned in time and WhatsApp closed the connection.
    QrExpired,
    Syncing,
    Connected,
    Disconnected(String),
    LoggedOut,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Avatar {
    Loading,
    None,
    Path(String),
}

#[derive(Default)]
pub struct AppState {
    pub status: Status,
    pub data: Chats,
    /// Where `data` is saved; `None` keeps it in memory only.
    repository: Option<Arc<dyn ChatRepository>>,
    /// The saved chats could be neither read nor copied, so saving would lose it.
    save_blocked: bool,
    /// Chat jid -> profile picture state (runtime only; files are cached on disk).
    pub avatars: HashMap<String, Avatar>,
    /// Message ids whose media is currently downloading.
    pub downloading: HashSet<String>,
    /// The ones among them that expired and wait for the phone to upload them again.
    pub asking_phone: HashSet<String>,
    /// Message ids whose download failed (so we don't retry in a loop).
    pub failed: HashSet<String>,
    /// What the user asked to do with a message (by id) once its file is downloaded.
    pub after_download: HashMap<String, AfterDownload>,
    /// Message id -> how far the text of its audio is.
    pub transcribing: HashMap<String, TranscriptionStep>,
    /// Downloaded files the app has to open.
    pub to_open: Vec<FileToOpen>,
    /// The user has Xat in front. The app says it; until then nobody is looking.
    pub foreground: bool,
    /// Group jid -> the jids of its participants, as the group knows them (runtime only).
    pub members: HashMap<String, Vec<String>>,
    /// Chats whose lost media was asked for (runtime only).
    pub repaired: HashSet<String>,
    /// The chat on screen.
    open_chat: Option<String>,
    /// The person in the open chat is online, as far as WhatsApp tells us.
    contact_online: bool,
    /// Notifications the app has to show or remove.
    pub notifications: Pending,
    /// Transient error/info shown in the UI.
    pub toast: Option<String>,
    /// Seconds that WhatsApp's clock is ahead of this computer's, which may be wrong.
    clock_offset: i64,
    /// Times of sent messages that WhatsApp confirmed before we knew their final id.
    early_times: Vec<(String, i64)>,
    /// Message id -> our reaction that WhatsApp has, while a new one is on its way.
    pub changing_reactions: HashMap<String, Option<Reaction>>,
    /// Link previews built for the composer, by link as written (runtime only).
    pub previews: HashMap<String, Preview>,
}

/// Save what changes from now on, every few seconds.
pub fn keep_saved(state: Shared) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(SAVE_EVERY);
            state.lock().unwrap().save();
        }
    });
}

impl AppState {
    pub fn load(repository: Arc<dyn ChatRepository>, ids: &'static dyn Ids) -> Self {
        let mut state = Self::default();
        match repository.load() {
            Ok(chats) => state.data = chats,
            Err(e) => {
                log::error!("{e}");
                state.toast = Some(match e {
                    LoadError::Damaged { copy } => {
                        localized_with(TextKey::ChatsDamaged, copy.to_string())
                    }
                    LoadError::Unreadable(_) => {
                        state.save_blocked = true;
                        localized(TextKey::ChatsUnreadable)
                    }
                });
            }
        }
        state.data.ids = ids;
        state.repository = Some(repository);
        state
    }

    pub fn save(&mut self) {
        let Some(repository) = &self.repository else {
            return;
        };
        if !self.data.dirty || self.save_blocked {
            return;
        }
        // On an error `dirty` stays set, so the next save tries again.
        match repository.save(&self.data) {
            Ok(()) => self.data.saved(),
            Err(e) => log::error!("{e}"),
        }
    }

    /// Show a pairing code that stays on screen for `lasts`.
    pub fn show_qr(&mut self, code: String, lasts: Duration, now: i64) {
        let expires_at = match self.status {
            Status::Qr { expires_at, .. } => expires_at,
            _ => now + (lasts + LATER_QR_CODES).as_secs() as i64,
        };
        self.status = Status::Qr { code, expires_at };
    }

    /// Whether to connect again for new pairing codes: only once the last ones have expired.
    pub fn restart_pairing(&mut self) -> bool {
        let expired = self.status == Status::QrExpired;
        if expired {
            self.status = Status::Starting;
        }
        expired
    }

    /// The time (Unix seconds) by WhatsApp's clock, as far as we know it.
    pub fn now(&self) -> i64 {
        chrono::Utc::now().timestamp() + self.clock_offset
    }

    /// WhatsApp says what time it is.
    pub fn set_clock(&mut self, now: i64) {
        self.clock_offset = now - chrono::Utc::now().timestamp();
    }

    /// WhatsApp says when it got the message `id` that we sent.
    pub fn confirm_time(&mut self, id: &str, ts: i64) {
        if !self.data.set_time(id, ts) {
            // Edits and deletions are confirmed too, and never claimed: keep only a few.
            if self.early_times.len() == MAX_EARLY_TIMES {
                self.early_times.remove(0);
            }
            self.early_times.push((id.to_string(), ts));
        }
    }

    /// The message we sent got its final id: use its time if it was already confirmed.
    pub fn claim_time(&mut self, id: &str) {
        if let Some(i) = self.early_times.iter().position(|(early, _)| early == id) {
            let (id, ts) = self.early_times.remove(i);
            self.data.set_time(&id, ts);
        }
    }

    /// The user opened this chat, or `None` if it is one of another channel. Returns whether that
    /// changes what was open here.
    pub fn open_chat(&mut self, jid: Option<&str>) -> bool {
        if self.open_chat.as_deref() == jid {
            return false;
        }
        self.open_chat = jid.map(Into::into);
        self.contact_online = false;
        true
    }

    /// Who we want to know about: the other person in the open chat. Only in front, because
    /// WhatsApp tells nothing about others to who is not online.
    pub fn contact_to_follow(&self) -> Option<String> {
        self.open_chat.clone().filter(|jid| {
            self.foreground
                && self.data.ids.kind(jid) == Kind::Person
                && !self.data.me.contains(jid)
        })
    }

    /// WhatsApp says that someone came online or left.
    pub fn set_contact_online(&mut self, jid: &str, online: bool) {
        // The same person can come with or without the number.
        let contact = self.contact_to_follow();
        if contact.is_some_and(|c| self.data.canonical(&c) == self.data.canonical(jid)) {
            self.contact_online = online;
        }
    }

    /// WhatsApp stops telling us about others, so what we knew is no longer true.
    pub fn forget_contact_online(&mut self) {
        self.contact_online = false;
    }

    pub fn is_online(&self, jid: &str) -> bool {
        self.contact_online
            && self.status == Status::Connected
            && self.open_chat.as_deref() == Some(jid)
    }

    /// The user has this chat open. Returns the messages that are now read, with their sender, if
    /// there was something to read and Xat is in front: behind other windows nobody sees them.
    pub fn read_chat(&mut self, jid: &str) -> Option<Vec<(String, Option<String>)>> {
        if !self.foreground {
            return None;
        }
        let chat = self.data.chats.get_mut(jid).filter(|c| c.unread > 0)?;
        let ids = chat
            .messages
            .iter()
            .rev()
            .filter(|m| !m.from_me && m.has_server_id() && !m.waiting)
            .take(chat.unread as usize)
            .map(|m| (m.id.clone(), m.sender_jid.clone()))
            .collect();
        chat.unread = 0;
        self.data.dirty = true;
        notifications::read(self, jid);
        Some(ids)
    }

    /// Wipe everything of the account (used after logout).
    pub fn clear(&mut self) {
        // The notifications of its chats go away too.
        let notifications = Pending {
            read: self.data.chats.keys().cloned().collect(),
            show: Vec::new(),
        };
        if let Some(repository) = &self.repository
            && let Err(e) = repository.clear()
        {
            log::error!("{e}");
        }
        *self = Self {
            status: std::mem::take(&mut self.status),
            data: Chats {
                ids: self.data.ids,
                dirty: true,
                ..Default::default()
            },
            repository: self.repository.take(),
            foreground: self.foreground,
            notifications,
            clock_offset: self.clock_offset,
            ..Default::default()
        };
    }
}

#[cfg(test)]
mod tests {
    use super::super::ports::SaveError;
    use super::*;
    use crate::adapters::whatsapp::WhatsAppIds;
    use crate::application::fakes::{chats, state};
    use std::sync::Mutex;

    const ANA: &str = "34600000001@s.whatsapp.net";
    const BERTA: &str = "34600000002@s.whatsapp.net";

    /// Answers `load` with an error, and fails the first `failures` saves.
    #[derive(Default)]
    struct FakeRepository {
        load_error: Mutex<Option<LoadError>>,
        failures: Mutex<u32>,
        saves: Mutex<u32>,
    }

    impl ChatRepository for FakeRepository {
        fn load(&self) -> Result<Chats, LoadError> {
            self.load_error
                .lock()
                .unwrap()
                .take()
                .map_or(Ok(chats()), Err)
        }

        fn save(&self, _: &Chats) -> Result<(), SaveError> {
            let mut failures = self.failures.lock().unwrap();
            if *failures > 0 {
                *failures -= 1;
                return Err(SaveError("disk full".into()));
            }
            *self.saves.lock().unwrap() += 1;
            Ok(())
        }

        fn clear(&self) -> Result<(), SaveError> {
            Ok(())
        }
    }

    fn started(repository: FakeRepository) -> (AppState, Arc<FakeRepository>) {
        let repository = Arc::new(repository);
        (AppState::load(repository.clone(), &WhatsAppIds), repository)
    }

    #[test]
    fn saves_only_when_something_changed() {
        let (mut st, repository) = started(FakeRepository::default());
        st.save();
        st.data.dirty = true;
        st.save();
        st.save();
        assert_eq!(*repository.saves.lock().unwrap(), 1);
    }

    #[test]
    fn a_failed_save_is_tried_again() {
        let (mut st, repository) = started(FakeRepository {
            failures: Mutex::new(1),
            ..Default::default()
        });
        st.data.dirty = true;
        st.save();
        assert!(st.data.dirty);
        st.save();
        assert!(!st.data.dirty);
        assert_eq!(*repository.saves.lock().unwrap(), 1);
    }

    #[test]
    fn damaged_chats_are_reported_and_saving_goes_on() {
        let error = LoadError::Damaged {
            copy: "copy.json".into(),
        };
        let (mut st, repository) = started(FakeRepository {
            load_error: Mutex::new(Some(error)),
            ..Default::default()
        });
        assert!(st.toast.as_deref().unwrap().contains("copy.json"));
        st.data.dirty = true;
        st.save();
        assert_eq!(*repository.saves.lock().unwrap(), 1);
    }

    #[test]
    fn logging_out_forgets_the_account() {
        let mut st = viewing(ANA);
        st.data.chat_mut(ANA);
        st.avatars
            .insert(ANA.into(), Avatar::Path("ana.jpg".into()));
        st.clear();
        assert!(st.data.chats.is_empty() && st.data.dirty && st.avatars.is_empty());
        assert_eq!(st.contact_to_follow(), None);
        assert_eq!(st.notifications.read, [ANA]);
        assert!(st.foreground);
    }

    #[test]
    fn unreadable_chats_are_never_saved_over_until_logout() {
        let (mut st, repository) = started(FakeRepository {
            load_error: Mutex::new(Some(LoadError::Unreadable("denied".into()))),
            ..Default::default()
        });
        assert!(st.toast.as_deref().unwrap().contains("will not be saved"));
        st.data.dirty = true;
        st.save();
        assert_eq!(*repository.saves.lock().unwrap(), 0);
        st.clear();
        st.save();
        assert_eq!(*repository.saves.lock().unwrap(), 1);
    }

    /// In front and connected, with this chat open.
    fn viewing(jid: &str) -> AppState {
        let mut st = AppState {
            status: Status::Connected,
            foreground: true,
            ..state()
        };
        assert!(st.open_chat(Some(jid)));
        st
    }

    #[test]
    fn the_open_contact_comes_and_goes() {
        let mut st = viewing(ANA);
        assert!(!st.is_online(ANA));
        st.set_contact_online(ANA, true);
        assert!(st.is_online(ANA));
        // Opened again to read a new message.
        assert!(!st.open_chat(Some(ANA)));
        assert!(st.is_online(ANA));
        st.set_contact_online(ANA, false);
        assert!(!st.is_online(ANA));
    }

    #[test]
    fn only_the_open_contact_counts() {
        let mut st = viewing(ANA);
        st.set_contact_online(BERTA, true);
        assert!(!st.is_online(ANA) && !st.is_online(BERTA));
        st.set_contact_online(ANA, true);
        st.open_chat(Some(BERTA));
        assert!(!st.is_online(ANA) && !st.is_online(BERTA));
        // Back to the first one: unknown until WhatsApp says it again.
        st.open_chat(Some(ANA));
        assert!(!st.is_online(ANA));
    }

    #[test]
    fn a_contact_is_known_without_the_number_too() {
        let mut st = viewing(ANA);
        st.data.add_alias("111@lid", ANA);
        st.set_contact_online("111@lid", true);
        assert!(st.is_online(ANA));
    }

    #[test]
    fn nobody_is_online_without_connection() {
        let mut st = viewing(ANA);
        st.set_contact_online(ANA, true);
        st.status = Status::Disconnected(String::new());
        assert!(!st.is_online(ANA));
        st.forget_contact_online();
        st.status = Status::Connected;
        assert!(!st.is_online(ANA));
    }

    #[test]
    fn only_people_are_followed_and_only_in_front() {
        assert_eq!(viewing(ANA).contact_to_follow().as_deref(), Some(ANA));
        assert_eq!(viewing("123@g.us").contact_to_follow(), None);
        assert_eq!(viewing("123@newsletter").contact_to_follow(), None);
        let mut st = viewing(ANA);
        st.data.me = vec![ANA.into()];
        assert_eq!(st.contact_to_follow(), None);
        let mut st = viewing(ANA);
        st.foreground = false;
        assert_eq!(st.contact_to_follow(), None);
    }

    #[test]
    fn messages_are_read_only_in_front() {
        let mut st = state();
        for id in ["old", "new"] {
            let message = serde_json::json!({
                "id": id, "from_me": false, "sender": null, "text": "hi", "ts": 1
            });
            let message = serde_json::from_value(message).unwrap();
            st.data.push_message(ANA, message, false);
        }
        st.data.chats.get_mut(ANA).unwrap().unread = 1;

        assert_eq!(st.read_chat(ANA), None);
        assert_eq!(st.data.chats[ANA].unread, 1);
        st.foreground = true;
        assert_eq!(st.read_chat(ANA), Some(vec![("new".to_string(), None)]));
        assert_eq!(st.data.chats[ANA].unread, 0);
        assert_eq!(st.read_chat(ANA), None);
    }

    #[test]
    fn the_codes_of_one_connection_share_a_deadline() {
        let mut st = state();
        let qr = |code: &str, expires_at| Status::Qr {
            code: code.into(),
            expires_at,
        };
        st.show_qr("first".into(), Duration::from_secs(60), 1_000);
        assert_eq!(st.status, qr("first", 1_160));
        st.show_qr("second".into(), Duration::from_secs(20), 1_060);
        assert_eq!(st.status, qr("second", 1_160));

        // A new connection starts its own.
        st.status = Status::Disconnected("Reconnecting…".into());
        st.show_qr("again".into(), Duration::from_secs(60), 2_000);
        assert_eq!(st.status, qr("again", 2_160));
    }

    #[test]
    fn pairing_restarts_only_after_the_codes_expire() {
        let mut st = AppState {
            status: Status::Connected,
            ..state()
        };
        assert!(!st.restart_pairing());
        assert_eq!(st.status, Status::Connected);

        st.status = Status::QrExpired;
        assert!(st.restart_pairing());
        assert_eq!(st.status, Status::Starting);
        assert!(!st.restart_pairing());
    }
}
