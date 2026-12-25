//! Link previews for the composer: each one is built once and kept while Xat runs.

use super::AppState;
use super::commands::Context;
use super::ports::LinkCard;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Finished previews kept at once.
const MAX_KEPT: usize = 64;
/// How long a message waits for its preview.
const PATIENCE: Duration = Duration::from_secs(5);

#[derive(Debug, Clone)]
pub enum Preview {
    Loading,
    Ready(Arc<LinkCard>),
    /// The page could not be read or has nothing to show; the link is sent as plain text.
    None,
}

/// Mark `link` as loading and build its preview, unless it is already known.
/// Returns whether the caller should run `fetch`.
pub fn claim(st: &mut AppState, link: &str) -> bool {
    if st.previews.contains_key(link) {
        return false;
    }
    // A small cache: drop finished entries now and then.
    if st.previews.len() >= MAX_KEPT {
        st.previews.retain(|_, p| matches!(p, Preview::Loading));
    }
    st.previews.insert(link.to_string(), Preview::Loading);
    true
}

/// Build the preview of `link` and keep the result.
pub async fn fetch(cx: &Context, link: String) {
    let (links, url) = (cx.tools.links.clone(), link.clone());
    let preview = match tokio::task::spawn_blocking(move || links.fetch(&url)).await {
        Ok(Ok(card)) => Preview::Ready(Arc::new(card)),
        Ok(Err(e)) => {
            log::info!("no preview for a link: {e}");
            Preview::None
        }
        Err(_) => Preview::None,
    };
    cx.state().previews.insert(link, preview);
}

/// The preview of `link`, building it if the composer had not (sent before the typing
/// pause). Gives up after a few seconds so a slow site doesn't hold the message back.
pub async fn wait(cx: &Context, link: &str) -> Option<Arc<LinkCard>> {
    if claim(&mut cx.state(), link) {
        let (cx, link) = (cx.clone(), link.to_string());
        tokio::spawn(async move { fetch(&cx, link).await });
    }
    let deadline = Instant::now() + PATIENCE;
    loop {
        let current = cx.state().previews.get(link).cloned();
        match current {
            Some(Preview::Ready(card)) => return Some(card),
            Some(Preview::Loading) if Instant::now() < deadline => {}
            _ => return None,
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::commands::Tools;
    use crate::testing::{FakeLinks, context, tools};
    use std::sync::atomic::Ordering;

    fn context_with(links: Arc<FakeLinks>) -> Context {
        let tools = Tools { links, ..tools() };
        Context { tools, ..context() }
    }

    #[tokio::test]
    async fn a_preview_is_built_once_and_reused() {
        let links = Arc::new(FakeLinks::default());
        let cx = context_with(links.clone());
        for _ in 0..2 {
            let card = wait(&cx, "https://example.com").await;
            assert_eq!(card.unwrap().preview.title, "Title");
        }
        assert_eq!(links.fetched.load(Ordering::Relaxed), 1);
    }

    #[tokio::test]
    async fn a_page_that_fails_gives_no_preview() {
        assert!(wait(&context(), "https://broken.example").await.is_none());
    }
}
