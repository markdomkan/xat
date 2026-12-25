//! Writing down what is said in an audio, when the user asks for it.

use super::commands::Context;
use super::ports::{Attachments, TranscriptionError, TranscriptionStep};
use super::{AppState, media};
use crate::domain::Media;
use crate::texts::{TextKey, localized, localized_with};

/// Whether this audio, the one of message `id`, can be written down now and is not yet.
pub fn is_possible(st: &AppState, id: &str, media: &Media) -> bool {
    media.is_audio()
        && media.transcript.is_none()
        && !st.transcribing.contains_key(id)
        && !st.transfers.is_in_progress(id)
}

/// Returns whether to go on with it, and then `run` does it.
pub fn request(st: &mut AppState, chat: &str, id: &str) -> bool {
    let media = st.data.message(chat, id).and_then(|m| m.media.as_ref());
    let start = media.is_some_and(|media| is_possible(st, id, media));
    if start {
        st.transcribing
            .insert(id.to_string(), TranscriptionStep::Writing);
    }
    start
}

/// Write down an audio (already marked as such in the state), downloading it first if needed.
pub async fn run(cx: &Context, attachments: Option<&dyn Attachments>, chat: &str, id: &str) {
    let written = write_down(cx, attachments, chat, id).await;
    let mut st = cx.state();
    st.transcribing.remove(id);
    match written {
        Some(Ok(text)) if text.is_empty() => st.toast = Some(localized(TextKey::NoSpeechFound)),
        Some(Ok(text)) => st.data.set_transcript(chat, id, text),
        Some(Err(e)) => {
            log::warn!("transcribing {id} failed: {e}");
            st.toast = Some(localized_with(TextKey::TranscriptionFailed, e.to_string()));
        }
        None => {}
    }
}

/// `None` if there is no file to listen to: the user already knows that its download failed.
async fn write_down(
    cx: &Context,
    attachments: Option<&dyn Attachments>,
    chat: &str,
    id: &str,
) -> Option<Result<String, TranscriptionError>> {
    if file(cx, chat, id).is_none() {
        media::download(cx, attachments?, chat, id).await;
    }
    let audio = file(cx, chat, id)?;
    let transcriber = cx.tools.transcriber.clone()?;
    let progress = progress(cx.clone(), id.to_string());
    let work = tokio::task::spawn_blocking(move || transcriber.transcribe(&audio, &progress));
    Some(
        work.await
            .unwrap_or_else(|e| Err(TranscriptionError(e.to_string()))),
    )
}

fn file(cx: &Context, chat: &str, id: &str) -> Option<String> {
    let st = cx.state();
    st.data.message(chat, id)?.media.as_ref()?.local.clone()
}

/// Shows each step, unless the user has logged out meanwhile.
fn progress(cx: Context, id: String) -> impl Fn(TranscriptionStep) {
    move |step| {
        if let Some(shown) = cx.state().transcribing.get_mut(&id) {
            *shown = step;
        }
        (cx.repaint)();
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/transcription.rs"]
mod tests;
