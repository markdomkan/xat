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
mod tests {
    use super::*;
    use crate::domain::MediaKind;
    use crate::testing::{ANA, FakeChannel, context, with_media};

    fn possible(cx: &Context) -> bool {
        let st = cx.state();
        let media = st.data.message(ANA, "a").unwrap().media.as_ref();
        is_possible(&st, "a", media.unwrap())
    }

    fn with_voice() -> Context {
        let cx = context();
        let mut st = cx.state();
        st.data
            .push_message(ANA, with_media("a", MediaKind::Voice), false);
        drop(st);
        cx
    }

    async fn transcribe(cx: &Context, channel: &FakeChannel) {
        assert!(request(&mut cx.state(), ANA, "a"));
        run(cx, Some(channel), ANA, "a").await;
        assert!(cx.state().transcribing.is_empty());
    }

    fn transcript(cx: &Context) -> Option<String> {
        let st = cx.state();
        let media = st.data.message(ANA, "a").unwrap().media.clone();
        media.unwrap().transcript
    }

    #[tokio::test]
    async fn the_audio_is_downloaded_and_its_text_kept() {
        let cx = with_voice();
        transcribe(&cx, &FakeChannel::default()).await;
        assert_eq!(transcript(&cx).as_deref(), Some("said in /files/a"));
        assert!(cx.state().data.dirty);
        assert!(!possible(&cx));
    }

    #[tokio::test]
    async fn it_can_be_tried_again_if_the_download_fails() {
        let cx = with_voice();
        transcribe(&cx, &FakeChannel::offline()).await;
        assert_eq!(transcript(&cx), None);
        assert!(cx.state().toast.is_some());
        assert!(possible(&cx));
    }

    #[test]
    fn it_is_asked_for_once_and_only_for_audios() {
        let cx = with_voice();
        let mut st = cx.state();
        assert!(request(&mut st, ANA, "a"));
        assert!(!request(&mut st, ANA, "a"));
        st.transcribing.clear();
        st.transfers.start("a");
        assert!(!request(&mut st, ANA, "a"));
        st.transfers.finish("a");
        let media = &mut st.data.message_mut(ANA, "a").unwrap().media;
        media.as_mut().unwrap().kind = MediaKind::Video;
        assert!(!request(&mut st, ANA, "a"));
    }

    #[tokio::test]
    async fn the_text_goes_away_with_a_deleted_message() {
        let cx = with_voice();
        transcribe(&cx, &FakeChannel::default()).await;
        let mut st = cx.state();
        st.data.apply_deletion(ANA, "a");
        assert!(st.data.message(ANA, "a").unwrap().media.is_none());
    }
}
