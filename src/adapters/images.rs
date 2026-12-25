//! What several adapters do with images.

use image::DynamicImage;
use image::codecs::jpeg::JpegEncoder;

pub fn jpeg(image: &DynamicImage, quality: u8) -> anyhow::Result<Vec<u8>> {
    let mut data = Vec::new();
    let encoder = JpegEncoder::new_with_quality(&mut data, quality);
    image.to_rgb8().write_with_encoder(encoder)?;
    Ok(data)
}

/// Landscape enough for the card of a link to show it as a banner.
pub fn is_wide(width: u32, height: u32) -> bool {
    width * 10 >= height * 13
}
