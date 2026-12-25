//! Writing down what is said in an audio, when the user asks for it.

use super::commands::Context;
use super::ports::{Attachments, TranscriptionError, TranscriptionStep};
use super::{AppState, media};
use crate::texts::{TextKey, localized, localized_with};

/// Whether the audio of a message can be written down now, and is not yet.
pub fn possible(st: &AppState, chat: &str, id: &str) -> bool {
    let media = st.data.find_msg(chat, id).and_then(|m| m.media.as_ref());
    media.is_some_and(|m| m.is_audio() && m.transcript.is_none())
        && !st.transcribing.contains_key(id)
        && !st.downloading.contains(id)
}

/// Returns whether to go on with it, and then `run` does it.
pub fn request(st: &mut AppState, chat: &str, id: &str) -> bool {
    let start = possible(st, chat, id);
    if start {
        st.transcribing
            .insert(id.to_string(), TranscriptionStep::Writing);
    }
    start
}

/// Write down an audio (already marked as such in the state), downloading it first if needed.
pub async fn run(cx: &Context, attachments: Option<&dyn Attachments>, chat: &str, id: &str) {
    let written = write_down(cx, attachments, chat, id).await;
    let mut st = cx.state.lock().unwrap();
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
    let transcriber = cx.transcriber.clone()?;
    let progress = progress(cx.clone(), id.to_string());
    let work = tokio::task::spawn_blocking(move || transcriber.transcribe(&audio, &progress));
    Some(
        work.await
            .unwrap_or_else(|e| Err(TranscriptionError(e.to_string()))),
    )
}

fn file(cx: &Context, chat: &str, id: &str) -> Option<String> {
    let st = cx.state.lock().unwrap();
    st.data.find_msg(chat, id)?.media.as_ref()?.local.clone()
}

/// Shows each step, unless the user has logged out meanwhile.
fn progress(cx: Context, id: String) -> impl Fn(TranscriptionStep) {
    move |step| {
        if let Some(shown) = cx.state.lock().unwrap().transcribing.get_mut(&id) {
            *shown = step;
        }
        (cx.repaint)();
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{FakeChannel, context};
    use super::*;
    use crate::domain::MediaKind;

    const ANA: &str = "34600000001@s.whatsapp.net";

    fn with_voice() -> Context {
        let cx = context();
        let message = serde_json::json!({
            "id": "a", "from_me": false, "sender": null, "text": "", "ts": 1,
            "media": {"kind": "Voice", "mime": "audio/ogg", "proto": "good"}
        });
        let message = serde_json::from_value(message).unwrap();
        let mut st = cx.state.lock().unwrap();
        st.data.push_message(ANA, message, false);
        drop(st);
        cx
    }

    async fn transcribe(cx: &Context, channel: &FakeChannel) {
        assert!(request(&mut cx.state.lock().unwrap(), ANA, "a"));
        run(cx, Some(channel), ANA, "a").await;
        assert!(cx.state.lock().unwrap().transcribing.is_empty());
    }

    fn transcript(cx: &Context) -> Option<String> {
        let st = cx.state.lock().unwrap();
        let media = st.data.find_msg(ANA, "a").unwrap().media.clone();
        media.unwrap().transcript
    }

    #[tokio::test]
    async fn the_audio_is_downloaded_and_its_text_kept() {
        let cx = with_voice();
        transcribe(&cx, &FakeChannel::default()).await;
        assert_eq!(transcript(&cx).as_deref(), Some("said in /files/a"));
        assert!(cx.state.lock().unwrap().data.dirty);
        assert!(!possible(&cx.state.lock().unwrap(), ANA, "a"));
    }

    #[tokio::test]
    async fn it_can_be_tried_again_if_the_download_fails() {
        let cx = with_voice();
        transcribe(&cx, &FakeChannel::offline()).await;
        assert_eq!(transcript(&cx), None);
        assert!(cx.state.lock().unwrap().toast.is_some());
        assert!(possible(&cx.state.lock().unwrap(), ANA, "a"));
    }

    #[test]
    fn it_is_asked_for_once_and_only_for_audios() {
        let cx = with_voice();
        let mut st = cx.state.lock().unwrap();
        assert!(request(&mut st, ANA, "a"));
        assert!(!request(&mut st, ANA, "a"));
        st.transcribing.clear();
        st.downloading.insert("a".into());
        assert!(!request(&mut st, ANA, "a"));
        st.downloading.clear();
        let media = &mut st.data.find_msg_mut(ANA, "a").unwrap().media;
        media.as_mut().unwrap().kind = MediaKind::Video;
        assert!(!request(&mut st, ANA, "a"));
    }

    #[tokio::test]
    async fn the_text_goes_away_with_a_deleted_message() {
        let cx = with_voice();
        transcribe(&cx, &FakeChannel::default()).await;
        let mut st = cx.state.lock().unwrap();
        st.data.apply_revoke(ANA, "a");
        assert!(st.data.find_msg(ANA, "a").unwrap().media.is_none());
    }
}
