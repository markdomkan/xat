//! The files of the messages: what the apps show of them, and downloading and opening them.

use super::XatCore;
use crate::application::AppState;
use crate::application::accounts::Account;
use crate::application::commands::Command;
use crate::application::opening::{self, AfterDownload};
use crate::application::ports::TranscriptionStep;
use crate::application::transcription;
use crate::domain::{Media, MediaKind};
use crate::texts::{TextKey, localized, localized_with};

#[derive(uniffi::Enum, Clone, Copy, PartialEq)]
pub enum MediaType {
    Image,
    Video,
    Gif,
    Audio,
    Voice,
    Document,
    Sticker,
}

impl From<MediaKind> for MediaType {
    fn from(kind: MediaKind) -> Self {
        match kind {
            MediaKind::Image => Self::Image,
            MediaKind::Video => Self::Video,
            MediaKind::Gif => Self::Gif,
            MediaKind::Audio => Self::Audio,
            MediaKind::Voice => Self::Voice,
            MediaKind::Document => Self::Document,
            MediaKind::Sticker => Self::Sticker,
        }
    }
}

#[derive(uniffi::Record, Clone)]
pub struct MediaItem {
    pub kind: MediaType,
    pub file_name: Option<String>,
    pub size: u64,
    pub width: u32,
    pub height: u32,
    pub seconds: u32,
    pub thumb_path: Option<String>,
    /// Amplitude levels (0..=100) for audio; empty when unknown.
    pub waveform: Vec<u8>,
    pub local_path: Option<String>,
    pub downloading: bool,
    /// Downloading, but waiting for expired media to be uploaded again.
    pub reuploading: bool,
    pub failed: bool,
    /// What is said in the audio, once it is written down.
    pub transcript: Option<String>,
    /// How far the transcript is, to show in its place.
    pub transcribing: Option<String>,
    /// The label of the action that writes it down, when it can be done.
    pub transcribe: Option<String>,
}

/// A downloaded file the app has to open.
#[derive(uniffi::Record, Clone)]
pub struct FileItem {
    pub path: String,
    pub kind: MediaType,
}

fn step_text(step: TranscriptionStep) -> String {
    match step {
        TranscriptionStep::Downloading { percent } => {
            localized_with(TextKey::PreparingTranscription, percent.to_string())
        }
        TranscriptionStep::Writing => localized(TextKey::Transcribing),
    }
}

impl XatCore {
    /// The media of the message `id`.
    pub(super) fn media_item(
        &self,
        account: &Account,
        st: &AppState,
        id: &str,
        media: &Media,
    ) -> MediaItem {
        let waveform = media.is_audio().then(|| account.waveforms.of(id, media));
        MediaItem {
            kind: media.kind.into(),
            file_name: media.file_name.clone(),
            size: media.size,
            width: media.width,
            height: media.height,
            seconds: media.seconds,
            thumb_path: media.thumb.clone(),
            waveform: waveform.unwrap_or_default(),
            local_path: media.local.clone(),
            downloading: st.transfers.is_in_progress(id),
            reuploading: st.transfers.is_reuploading(id),
            failed: st.transfers.has_failed(id),
            transcript: media.transcript.clone(),
            transcribing: st.transcribing.get(id).copied().map(step_text),
            transcribe: self.transcribe_label(st, id, media),
        }
    }

    fn transcribe_label(&self, st: &AppState, id: &str, media: &Media) -> Option<String> {
        let transcriber = self.transcriber.as_ref()?;
        if !transcription::is_possible(st, id, media) {
            return None;
        }
        Some(match transcriber.first_download() {
            Some(bytes) => {
                let megabytes = bytes / 1_000_000;
                localized_with(TextKey::TranscribeFirstTime, megabytes.to_string())
            }
            None => localized(TextKey::Transcribe),
        })
    }

    /// Do `what` with the file of a message, downloading it first if needed.
    pub(super) fn with_file(&self, chat: &str, id: String, what: AfterDownload) {
        let Some((account, chat)) = self.find(chat) else {
            return;
        };
        let player = self.player.as_ref();
        let download = opening::request(&mut account.state(), player, chat, &id, what);
        if download {
            let chat = chat.to_string();
            account.send(Command::Download { chat, id });
        }
        (self.notify)();
    }
}

#[uniffi::export]
impl XatCore {
    /// The message is on screen: pictures and stickers download by themselves.
    pub fn message_seen(&self, chat: String, id: String) {
        if let Some((account, chat)) = self.find(&chat)
            && opening::downloads_when_seen(&account.state(), chat, &id)
        {
            let chat = chat.to_string();
            account.send(Command::Download { chat, id });
        }
    }

    /// Open the file of a message, downloading it first if needed. When it is ready,
    /// `take_files_to_open` returns it.
    pub fn open_file(&self, chat: String, id: String) {
        self.with_file(&chat, id, AfterDownload::Open);
    }

    /// Files of this chat that are ready for the app to open, once.
    pub fn take_files_to_open(&self, chat: String) -> Vec<FileItem> {
        let Some((account, chat)) = self.find(&chat) else {
            return vec![];
        };
        let files = opening::take_files(&mut account.state(), chat);
        let files = files.into_iter().map(|file| FileItem {
            path: file.path,
            kind: file.kind.into(),
        });
        files.collect()
    }

    /// Write down what an audio says, downloading it first if needed.
    pub fn transcribe(&self, chat: String, id: String) {
        if let Some((account, chat)) = self.find(&chat)
            && transcription::request(&mut account.state(), chat, &id)
        {
            let chat = chat.to_string();
            account.send(Command::Transcribe { chat, id });
            (self.notify)();
        }
    }
}
