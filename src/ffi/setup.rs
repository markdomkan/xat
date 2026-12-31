//! Puts the pieces together: which adapters each account uses. Nothing else knows them all.

use super::Core;
use crate::adapters::audio::{AudioPlayer, DefaultMicrophone, FileWaveforms};
use crate::adapters::chats_db::ChatsDb;
use crate::adapters::files::DiskFiles;
use crate::adapters::storage::{Folder, data_dir};
use crate::adapters::web::WebPreviews;
use crate::adapters::{self, whatsapp};
#[cfg(debug_assertions)]
use crate::adapters::{own_chat, simulated};
use crate::application::accounts::{Account, Accounts, Profile};
use crate::application::commands::{self, Command, Context, Notify, Tools};
use crate::application::ports::{Channel, Features};
use crate::application::voice_notes::VoiceNotes;
use crate::application::waveforms::{CarriedWaveform, Waveforms};
use crate::application::{AppState, keep_saved};
use crate::news::{GitHubReleases, News, SeenVersionFile};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::{self, UnboundedSender};

/// Threads of each account.
const WORKERS: usize = 2;

/// What it takes to start an account.
pub struct Setup {
    pub channel: &'static str,
    pub profile: &'static Profile,
    pub features: Features,
    pub state: AppState,
    pub folder: Folder,
    pub waveform: CarriedWaveform,
    /// It is called inside the runtime where the channel can leave its tasks.
    pub connect: fn(Context) -> Arc<dyn Channel>,
}

/// The accounts of the user.
pub fn chosen() -> Vec<Setup> {
    #[cfg(debug_assertions)]
    if std::env::var_os("XAT_SIMULATED").is_some() {
        let second = Setup {
            channel: simulated::SECOND_NAME,
            profile: &simulated::SECOND_PROFILE,
            connect: simulated::connect_second,
            ..simulated()
        };
        let setups = [simulated(), second].into_iter();
        return setups.take(simulated::channels()).collect();
    }
    #[cfg(debug_assertions)]
    if std::env::var_os(own_chat::SERVER_VARIABLE).is_some() {
        return vec![whatsapp(), own_chat()];
    }
    vec![whatsapp()]
}

fn whatsapp() -> Setup {
    let folder = whatsapp::folder();
    let chats = ChatsDb::new(folder.file("chats-whatsapp.db"), folder.file("chats.json"));
    Setup {
        channel: whatsapp::NAME,
        profile: &whatsapp::PROFILE,
        features: whatsapp::FEATURES,
        state: AppState::load(Arc::new(chats), &whatsapp::WhatsAppIds),
        folder,
        waveform: whatsapp::waveform,
        connect: whatsapp::connect,
    }
}

#[cfg(debug_assertions)]
fn own_chat() -> Setup {
    let folder = own_chat::folder();
    let chats = ChatsDb::new(folder.file("chats.db"), folder.file("chats.json"));
    Setup {
        channel: own_chat::NAME,
        profile: &own_chat::PROFILE,
        features: own_chat::FEATURES,
        state: AppState::load(Arc::new(chats), &own_chat::OwnChatIds),
        folder,
        waveform: |_| None,
        connect: own_chat::connect,
    }
}

#[cfg(debug_assertions)]
pub fn simulated() -> Setup {
    let mut state = AppState::default();
    state.data.ids = &simulated::SimulatedIds;
    Setup {
        channel: simulated::NAME,
        profile: &simulated::PROFILE,
        features: simulated::features(),
        state,
        folder: simulated::folder(),
        waveform: |_| None,
        connect: simulated::connect,
    }
}

pub fn news() -> News {
    News::new(
        Arc::new(GitHubReleases),
        Arc::new(SeenVersionFile(data_dir().join("seen-version"))),
        env!("CARGO_PKG_VERSION"),
        whatsapp::has_session(&whatsapp::folder()),
    )
}

/// In the background: it asks the network.
pub fn look_for_news(news: Arc<News>, notify: Notify) {
    std::thread::spawn(move || {
        if news.check() {
            notify();
        }
    });
}

/// Each account works on threads of its own, until Xat closes.
fn run(
    channel: &str,
    cx: Context,
    connect: fn(Context) -> Arc<dyn Channel>,
) -> UnboundedSender<Command> {
    let (tx, orders) = mpsc::unbounded_channel();
    std::thread::Builder::new()
        .name(channel.into())
        .spawn(move || {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(WORKERS)
                .enable_all()
                .build()
                .expect("tokio runtime");
            runtime.block_on(async {
                let channel = connect(cx.clone());
                commands::serve(cx, channel, orders).await;
            });
        })
        .expect("thread of an account");
    tx
}

/// `notify` is called whenever something changes.
pub fn start(notify: Notify, setups: Vec<Setup>, news: Arc<News>) -> Arc<Core> {
    let player = Arc::new(AudioPlayer::start(notify.clone()));
    let transcriber = adapters::transcriber();
    let start = |setup: Setup| {
        let state = Arc::new(Mutex::new(setup.state));
        keep_saved(state.clone());
        let tools = Tools {
            links: Arc::new(WebPreviews(setup.folder.clone())),
            files: Arc::new(DiskFiles(setup.folder)),
            player: player.clone(),
            transcriber: transcriber.clone(),
        };
        Account {
            channel: setup.channel,
            profile: setup.profile,
            features: setup.features,
            waveforms: Waveforms::new(setup.waveform, Arc::new(FileWaveforms)),
            commands: run(
                setup.channel,
                Context::new(state.clone(), tools, notify.clone()),
                setup.connect,
            ),
            state,
        }
    };
    Arc::new(Core {
        accounts: Accounts(setups.into_iter().map(start).collect()),
        voice: VoiceNotes::new(Arc::new(DefaultMicrophone), player.clone()),
        transcriber,
        player,
        notify,
        news,
    })
}
