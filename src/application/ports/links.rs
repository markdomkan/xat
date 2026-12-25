use crate::domain::LinkPreview;

/// Builds the preview card of a link. Blocking.
pub trait LinkPreviews: Send + Sync {
    fn fetch(&self, link: &str) -> Result<LinkCard, PreviewError>;
}

/// A preview ready to go with a message.
#[derive(Debug, Clone, Default)]
pub struct LinkCard {
    /// What is shown, here and in our copy of the message.
    pub preview: LinkPreview,
    /// Small JPEG that goes inside the message.
    pub thumbnail: Option<Vec<u8>>,
    /// Larger one, for the channels that take it apart.
    pub large_thumbnail: Option<Jpeg>,
}

#[derive(Debug, Clone)]
pub struct Jpeg {
    pub data: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct PreviewError(pub String);
