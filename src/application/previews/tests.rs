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
