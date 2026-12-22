//! The sound output, on its own thread.

use super::audio;
use crate::application::commands::Notify;
use crate::application::ports;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// What is sounding, updated while it plays.
#[derive(Debug, Clone, Default)]
pub struct Playback {
    pub id: Option<String>,
    pub paused: bool,
    /// In seconds.
    pub position: f32,
    pub duration: f32,
}

enum Order {
    File {
        id: String,
        path: String,
        from: f32,
    },
    Samples {
        id: String,
        samples: Vec<f32>,
        rate: u32,
    },
    Toggle,
    Stop,
    Seek(f32),
}

pub struct AudioPlayer {
    orders: Mutex<Sender<Order>>,
    now: Arc<Mutex<Playback>>,
}

impl AudioPlayer {
    /// `notify` is called whenever the progress changes.
    pub fn start(notify: Notify) -> Self {
        let (orders, inbox) = channel();
        let now = Arc::new(Mutex::new(Playback::default()));
        let published = now.clone();
        std::thread::Builder::new()
            .name("audio".into())
            .spawn(move || {
                let mut player = audio::Player::default();
                let mut was_playing = false;
                loop {
                    match inbox.recv_timeout(Duration::from_millis(100)) {
                        Ok(order) => obey(&mut player, order),
                        Err(RecvTimeoutError::Timeout) => {}
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                    let _ = player.progress(); // clears state when finished
                    let playing = player.playing.is_some();
                    *published.lock().unwrap() = Playback {
                        id: player.playing.clone(),
                        paused: player.is_paused(),
                        position: player.position(),
                        duration: player.duration,
                    };
                    if playing || was_playing {
                        notify();
                    }
                    was_playing = playing;
                }
            })
            .expect("audio thread");
        Self {
            orders: Mutex::new(orders),
            now,
        }
    }

    pub fn now(&self) -> Playback {
        self.now.lock().unwrap().clone()
    }

    pub fn play_samples(&self, id: &str, samples: Vec<f32>, rate: u32) {
        self.order(Order::Samples {
            id: id.to_string(),
            samples,
            rate,
        });
    }

    pub fn toggle_pause(&self) {
        self.order(Order::Toggle);
    }

    pub fn stop(&self) {
        self.order(Order::Stop);
    }

    /// Go to a fraction (0..=1) of what is playing.
    pub fn seek(&self, fraction: f32) {
        self.order(Order::Seek(fraction));
    }

    fn order(&self, order: Order) {
        let _ = self.orders.lock().unwrap().send(order);
    }
}

impl ports::Player for AudioPlayer {
    fn play(&self, id: &str, path: &str, from: f32) {
        self.order(Order::File {
            id: id.to_string(),
            path: path.to_string(),
            from,
        });
    }
}

fn obey(player: &mut audio::Player, order: Order) {
    match order {
        Order::File { id, path, from } => match player.play(&id, &path) {
            Ok(()) if from > 0.0 => player.seek(from),
            Ok(()) => {}
            Err(e) => log::warn!("play failed: {e}"),
        },
        Order::Samples { id, samples, rate } => {
            if let Err(e) = player.play_samples(&id, &samples, rate) {
                log::warn!("preview failed: {e}");
            }
        }
        Order::Toggle => player.toggle_pause(),
        Order::Stop => player.stop(),
        Order::Seek(fraction) => player.seek(fraction),
    }
}
