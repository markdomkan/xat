//! Link previews for the composer: each one is built once and kept while Xat runs.

use super::ports::{Fetched, LinkPreviews};
use super::state::AppState;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Debug, Clone)]
pub enum Preview {
    Loading,
    Ready(Arc<Fetched>),
    /// The page could not be read or has nothing to show; the link is sent as plain text.
    None,
}

/// Mark `link` as loading and build its preview, unless it is already known.
/// Returns true when the caller should run `fetch`.
pub fn claim(st: &mut AppState, link: &str) -> bool {
    if st.previews.contains_key(link) {
        return false;
    }
    // A small cache: drop finished entries now and then.
    if st.previews.len() >= 64 {
        st.previews.retain(|_, p| matches!(p, Preview::Loading));
    }
    st.previews.insert(link.to_string(), Preview::Loading);
    true
}

/// Build the preview of `link` and keep the result.
pub async fn fetch(state: &Mutex<AppState>, previews: Arc<dyn LinkPreviews>, link: String) {
    let l = link.clone();
    let preview = match tokio::task::spawn_blocking(move || previews.fetch(&l)).await {
        Ok(Ok(f)) => Preview::Ready(Arc::new(f)),
        Ok(Err(e)) => {
            log::info!("no preview for {link}: {e}");
            Preview::None
        }
        Err(_) => Preview::None,
    };
    state.lock().unwrap().previews.insert(link, preview);
}

/// The preview of `link`, building it if the composer had not (sent before the typing
/// pause). Gives up after a few seconds so a slow site doesn't hold the message back.
pub async fn wait(
    state: &Arc<Mutex<AppState>>,
    previews: &Arc<dyn LinkPreviews>,
    link: &str,
) -> Option<Arc<Fetched>> {
    if claim(&mut state.lock().unwrap(), link) {
        let (state, previews, link) = (state.clone(), previews.clone(), link.to_string());
        tokio::spawn(async move { fetch(&state, previews, link).await });
    }
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        let current = state.lock().unwrap().previews.get(link).cloned();
        match current {
            Some(Preview::Ready(f)) => return Some(f),
            Some(Preview::Loading) if std::time::Instant::now() < deadline => {}
            _ => return None,
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::super::ports::PreviewError;
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    #[derive(Default)]
    struct FakePreviews {
        calls: AtomicU32,
    }

    impl LinkPreviews for FakePreviews {
        fn fetch(&self, link: &str) -> Result<Fetched, PreviewError> {
            self.calls.fetch_add(1, Ordering::Relaxed);
            if link.contains("broken") {
                return Err(PreviewError("no page".into()));
            }
            Ok(Fetched {
                matched: link.into(),
                title: "Title".into(),
                description: String::new(),
                thumb: None,
                hq: None,
                thumb_path: None,
                wide: false,
            })
        }
    }

    #[tokio::test]
    async fn a_preview_is_built_once_and_reused() {
        let state = Arc::default();
        let fake = Arc::new(FakePreviews::default());
        let previews: Arc<dyn LinkPreviews> = fake.clone();
        for _ in 0..2 {
            let p = wait(&state, &previews, "https://example.com").await;
            assert_eq!(p.unwrap().title, "Title");
        }
        assert_eq!(fake.calls.load(Ordering::Relaxed), 1);
    }

    #[tokio::test]
    async fn a_page_that_fails_gives_no_preview() {
        let previews: Arc<dyn LinkPreviews> = Arc::new(FakePreviews::default());
        assert!(
            wait(&Arc::default(), &previews, "https://broken.example")
                .await
                .is_none()
        );
    }
}
