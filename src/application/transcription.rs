//! Writing down what is said in an audio, when the user asks for it.

use super::ports::{Attachments, TranscriptionStep};
use super::{AppState, commands::Context, media};
use crate::domain::MediaKind;
use crate::texts::{TextKey, localized, localized_with};

/// Whether the audio of a message can be written down, and is not yet.
pub fn possible(st: &AppState, chat: &str, id: &str) -> bool {
    let audio = |kind| matches!(kind, MediaKind::Voice | MediaKind::Audio);
    let media = st.data.find_msg(chat, id).and_then(|m| m.media.as_ref());
    media.is_some_and(|m| audio(m.kind) && m.transcript.is_none())
        && !st.transcribing.contains_key(id)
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
    let file = || {
        let st = cx.state.lock().unwrap();
        st.data.find_msg(chat, id)?.media.as_ref()?.local.clone()
    };
    if file().is_none()
        && let Some(attachments) = attachments
    {
        media::download(cx, attachments, chat, id).await;
    }
    // If it could not be downloaded, the user already knows.
    let result = match (file(), cx.transcriber.clone()) {
        (Some(path), Some(transcriber)) => {
            let (cx, id) = (cx.clone(), id.to_string());
            let progress = move |step| {
                let mut st = cx.state.lock().unwrap();
                // After logging out there is nothing to show.
                if let Some(shown) = st.transcribing.get_mut(&id) {
                    *shown = step;
                }
                drop(st);
                (cx.repaint)();
            };
            let work = move || transcriber.transcribe(&path, &progress);
            let done = tokio::task::spawn_blocking(work).await;
            Some(done.unwrap_or_else(|e| Err(super::ports::TranscriptionError(e.to_string()))))
        }
        _ => None,
    };
    let mut st = cx.state.lock().unwrap();
    st.transcribing.remove(id);
    match result {
        Some(Ok(text)) if text.is_empty() => st.toast = Some(localized(TextKey::NoSpeechFound)),
        Some(Ok(text)) => {
            if let Some(m) = st.data.find_msg_mut(chat, id)
                && let Some(media) = &mut m.media
            {
                media.transcript = Some(text);
                st.data.dirty = true;
            }
        }
        Some(Err(e)) => {
            log::warn!("transcribing {id} failed: {e}");
            st.toast = Some(localized_with(TextKey::TranscriptionFailed, e.to_string()));
        }
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{FakeChannel, context};
    use super::*;

    const ANA: &str = "34600000001@s.whatsapp.net";

    fn with_voice(proto: &str) -> Context {
        let cx = context();
        let message = serde_json::json!({
            "id": "a", "from_me": false, "sender": null, "text": "", "ts": 1,
            "media": {"kind": "Voice", "mime": "audio/ogg", "proto": proto}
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
        let cx = with_voice("good");
        transcribe(&cx, &FakeChannel::default()).await;
        assert_eq!(transcript(&cx).as_deref(), Some("said in /files/a"));
        assert!(cx.state.lock().unwrap().data.dirty);
        assert!(!possible(&cx.state.lock().unwrap(), ANA, "a"));
    }

    #[tokio::test]
    async fn it_can_be_tried_again_if_the_download_fails() {
        let cx = with_voice("good");
        transcribe(&cx, &FakeChannel::offline()).await;
        assert_eq!(transcript(&cx), None);
        assert!(cx.state.lock().unwrap().toast.is_some());
        assert!(possible(&cx.state.lock().unwrap(), ANA, "a"));
    }

    #[test]
    fn it_is_asked_for_once_and_only_for_audios() {
        let cx = with_voice("good");
        let mut st = cx.state.lock().unwrap();
        assert!(request(&mut st, ANA, "a"));
        assert!(!request(&mut st, ANA, "a"));
        st.transcribing.clear();
        let media = &mut st.data.find_msg_mut(ANA, "a").unwrap().media;
        media.as_mut().unwrap().kind = MediaKind::Video;
        assert!(!request(&mut st, ANA, "a"));
    }

    #[tokio::test]
    async fn the_text_goes_away_with_a_deleted_message() {
        let cx = with_voice("good");
        transcribe(&cx, &FakeChannel::default()).await;
        let mut st = cx.state.lock().unwrap();
        st.data.apply_revoke(ANA, "a");
        assert!(st.data.find_msg(ANA, "a").unwrap().media.is_none());
    }
}
