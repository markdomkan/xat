//! The preview cards of the links.

use crate::domain::{LinkPreview, absolute, host};

#[derive(uniffi::Record, Clone, PartialEq)]
pub struct LinkItem {
    /// Absolute URL to open (`https://` added when the text had none).
    pub url: String,
    /// Host shown under the title, without `www.`.
    pub domain: String,
    pub title: String,
    pub description: String,
    pub thumb_path: Option<String>,
    /// The thumbnail is landscape: show it as a banner above the title.
    pub thumb_wide: bool,
}

impl From<&LinkPreview> for LinkItem {
    fn from(link: &LinkPreview) -> Self {
        Self {
            url: absolute(&link.url),
            domain: host(&link.url),
            title: link.title.clone(),
            description: link.description.clone(),
            thumb_path: link.thumb.clone(),
            thumb_wide: link.wide,
        }
    }
}
