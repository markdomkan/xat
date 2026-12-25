//! The sound output, on its own thread.

use super::speakers::Speakers;
use crate::application::commands::Notify;
use crate::application::ports::{Player, Playing};
use crate::domain::Recording;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// How often the progress changes.
const UPDATE: Duration = Duration::from_millis(100);

enum Order {
    File { id: String, path: String, from: f32 },
    Recording { id: String, recording: Recording },
    TogglePause,
    Stop,
    Seek(f32),
}

pub struct AudioPlayer {
    orders: Mutex<Sender<Order>>,
    now: Arc<Mutex<Playing>>,
}

impl AudioPlayer {
    /// `notify` is called whenever the progress changes.
    pub fn start(notify: Notify) -> Self {
        let (orders, inbox) = channel();
        let now = Arc::new(Mutex::new(Playing::default()));
        let published = now.clone();
        std::thread::Builder::new()
            .name("audio".into())
            .spawn(move || work(&inbox, &published, &notify))
            .expect("audio thread");
        Self {
            orders: Mutex::new(orders),
            now,
        }
    }

    fn order(&self, order: Order) {
        let _ = self.orders.lock().unwrap().send(order);
    }
}

impl Player for AudioPlayer {
    fn play(&self, id: &str, path: &str, from: f32) {
        self.order(Order::File {
            id: id.to_string(),
            path: path.to_string(),
            from,
        });
    }

    fn play_recording(&self, id: &str, recording: Recording) {
        let id = id.to_string();
        self.order(Order::Recording { id, recording });
    }

    fn toggle_pause(&self) {
        self.order(Order::TogglePause);
    }

    fn seek(&self, fraction: f32) {
        self.order(Order::Seek(fraction));
    }

    fn stop(&self) {
        self.order(Order::Stop);
    }

    fn now(&self) -> Playing {
        self.now.lock().unwrap().clone()
    }
}

/// Obeys the orders until nobody can give them any more.
fn work(inbox: &Receiver<Order>, published: &Mutex<Playing>, notify: &Notify) {
    let mut speakers = Speakers::default();
    let mut was_playing = false;
    loop {
        match inbox.recv_timeout(UPDATE) {
            Ok(order) => obey(&mut speakers, order),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        speakers.check_end();
        let now = speakers.now();
        let is_playing = now.id.is_some();
        *published.lock().unwrap() = now;
        if is_playing || was_playing {
            notify();
        }
        was_playing = is_playing;
    }
}

fn obey(speakers: &mut Speakers, order: Order) {
    match order {
        Order::File { id, path, from } => match speakers.play_file(id, &path) {
            Ok(()) if from > 0.0 => speakers.seek(from),
            Ok(()) => {}
            Err(e) => log::warn!("play failed: {e}"),
        },
        Order::Recording { id, recording } => {
            if let Err(e) = speakers.play_recording(id, recording) {
                log::warn!("playing a recording failed: {e}");
            }
        }
        Order::TogglePause => speakers.toggle_pause(),
        Order::Stop => speakers.stop(),
        Order::Seek(fraction) => speakers.seek(fraction),
    }
}
