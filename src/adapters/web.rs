//! Previews of the links in our messages. The sender's computer builds them: it fetches the page
//! and reads its Open Graph tags, so who receives the message never contacts the site.

mod html;
pub mod releases;

use self::html::Page;
use super::images::{is_wide, jpeg};
use super::storage::Folder;
use crate::application::ports::{Jpeg, LinkCard, LinkPreviews, PreviewError};
use crate::domain::{LinkPreview, absolute};
use std::io::Read;
use std::time::Duration;
use ureq::{Agent, Body, http::Response};

/// Sites serve their Open Graph tags (and skip cookie walls) to WhatsApp's own fetcher.
const USER_AGENT: &str = "WhatsApp/2.24.6.77 A";
const TIMEOUT: Duration = Duration::from_secs(8);
/// Enough for the `<head>` of almost any page.
const MAX_HTML: u64 = 768 * 1024;
const MAX_IMAGE: u64 = 8 * 1024 * 1024;
/// Characters.
const MAX_TITLE: usize = 200;
const MAX_DESCRIPTION: usize = 300;
/// Smaller images are icons and tracking pixels.
const MIN_SIDE: u32 = 64;

const TITLE: &[&str] = &["og:title", "twitter:title"];
const DESCRIPTION: &[&str] = &["og:description", "twitter:description", "description"];
const IMAGE: &[&str] = &[
    "og:image:secure_url",
    "og:image",
    "og:image:url",
    "twitter:image",
    "twitter:image:src",
];

/// Reads the pages from this computer, and keeps their images in the folder of the channel.
pub struct WebPreviews(pub Folder);

impl LinkPreviews for WebPreviews {
    fn fetch(&self, link: &str) -> Result<LinkCard, PreviewError> {
        fetch(link, &self.0).map_err(|e| PreviewError(e.to_string()))
    }
}

/// Fetch the page behind `link` and build its preview.
fn fetch(link: &str, folder: &Folder) -> anyhow::Result<LinkCard> {
    let agent = agent();
    let (page, url) = download_page(&agent, link)?;
    let title = page.first(TITLE).unwrap_or(&page.title);
    let preview = LinkPreview {
        url: link.to_string(),
        title: clip(title, MAX_TITLE),
        description: clip(page.first(DESCRIPTION).unwrap_or_default(), MAX_DESCRIPTION),
        ..Default::default()
    };
    if preview.title.is_empty() && preview.description.is_empty() {
        anyhow::bail!("the page has no title or description");
    }
    let image = page.first(IMAGE).map(|image| resolve(&url, image));
    let thumbnails = image.map(|image| Thumbnails::download(&agent, &image));
    Ok(match thumbnails {
        Some(Ok(thumbnails)) => thumbnails.complete(preview, folder),
        Some(Err(e)) => {
            log::debug!("a preview without its image: {e}");
            preview.into()
        }
        None => preview.into(),
    })
}

impl From<LinkPreview> for LinkCard {
    fn from(preview: LinkPreview) -> Self {
        Self {
            preview,
            ..Default::default()
        }
    }
}

fn agent() -> Agent {
    Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .max_redirects(5)
        .user_agent(USER_AGENT)
        .build()
        .into()
}

/// The page and its address, after the redirections.
fn download_page(agent: &Agent, link: &str) -> anyhow::Result<(Page, String)> {
    let response = agent
        .get(escape_spaces(&absolute(link)))
        .header("Accept", "text/html,application/xhtml+xml;q=0.9,*/*;q=0.5")
        .header("Accept-Language", "es-ES,es;q=0.9,en;q=0.8")
        .call()?;
    let url = ureq::ResponseExt::get_uri(&response).to_string();
    let content_type = response.headers().get("content-type");
    let content_type = content_type.and_then(|v| v.to_str().ok());
    if let Some(other) = content_type.filter(|t| !t.to_ascii_lowercase().contains("html")) {
        anyhow::bail!("not a web page ({other})");
    }
    let html = read(response, MAX_HTML)?;
    Ok((Page::parse(&String::from_utf8_lossy(&html)), url))
}

fn escape_spaces(url: &str) -> String {
    url.replace(' ', "%20")
}

/// At most `limit` bytes.
fn read(response: Response<Body>, limit: u64) -> anyhow::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let body = response.into_body().into_reader();
    body.take(limit).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// The image of a page in the two sizes that a message can carry.
struct Thumbnails {
    small: Vec<u8>,
    large: Jpeg,
    wide: bool,
}

impl Thumbnails {
    fn download(agent: &Agent, url: &str) -> anyhow::Result<Self> {
        let bytes = read(agent.get(escape_spaces(url)).call()?, MAX_IMAGE)?;
        let image = image::load_from_memory(&bytes)?;
        if image.width().min(image.height()) < MIN_SIDE {
            anyhow::bail!("image too small");
        }
        let large = image.thumbnail(720, 720);
        Ok(Self {
            small: jpeg(&image.thumbnail(300, 300), 60)?,
            large: Jpeg {
                data: jpeg(&large, 75)?,
                width: large.width(),
                height: large.height(),
            },
            wide: is_wide(image.width(), image.height()),
        })
    }

    fn complete(self, preview: LinkPreview, folder: &Folder) -> LinkCard {
        let name = format!("preview-{:016x}.jpg", hash(&preview.url));
        let path = folder.media().join(name);
        let saved = std::fs::write(&path, &self.large.data).is_ok();
        LinkCard {
            preview: LinkPreview {
                thumb: saved.then(|| path.to_string_lossy().into_owned()),
                wide: self.wide,
                ..preview
            },
            thumbnail: Some(self.small),
            large_thumbnail: Some(self.large),
        }
    }
}

/// FNV-1a: the same link always has the same file.
fn hash(text: &str) -> u64 {
    text.bytes()
        .fold(1_469_598_103_934_665_603_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01B3)
        })
}

/// At most `max` characters, cut at a word when possible.
fn clip(text: &str, max: usize) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() <= max {
        return text;
    }
    let cut: String = text.chars().take(max).collect();
    let cut = match cut.rfind(' ') {
        Some(space) if space > max / 2 => &cut[..space],
        _ => &cut,
    };
    format!("{}…", cut.trim_end_matches([',', '.', ';', ':', ' ']))
}

/// The address of `link` (as found in the page) from the one of the page.
fn resolve(page: &str, link: &str) -> String {
    let link = link.trim();
    let lower = link.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return link.to_string();
    }
    let (scheme, rest) = page.split_once("://").unwrap_or(("https", page));
    if let Some(without_scheme) = link.strip_prefix("//") {
        return format!("{scheme}://{without_scheme}");
    }
    let host_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let origin = format!("{scheme}://{}", &rest[..host_end]);
    if link.starts_with('/') {
        return format!("{origin}{link}");
    }
    let path = rest[host_end..].split(['?', '#']).next().unwrap_or("");
    let folder = path.rfind('/').map_or("/", |slash| &path[..=slash]);
    format!("{origin}{folder}{link}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_open_graph() {
        let html = r#"<html><head><title>Fallback &amp; co</title>
        <meta property="og:title" content="Caf&eacute; &quot;Big&quot; &#8212; ñ">
        <meta name='description' content='Desc > with arrow'/>
        <META PROPERTY=og:image CONTENT=/img/a.png>
        </head><body><meta property="og:title" content="ignored"></body></html>"#;
        let p = Page::parse(html);
        assert_eq!(p.title, "Fallback & co");
        assert_eq!(p.first(&["og:title"]).unwrap(), "Caf&eacute; \"Big\" — ñ");
        assert_eq!(
            p.first(&["og:description", "description"]).unwrap(),
            "Desc > with arrow"
        );
        assert_eq!(
            resolve("https://a.com/x/y.html", p.first(&["og:image"]).unwrap()),
            "https://a.com/img/a.png"
        );
        assert_eq!(
            resolve("https://a.com/x/y.html", "b.png"),
            "https://a.com/x/b.png"
        );
        assert_eq!(
            resolve("https://a.com", "//cdn.a.com/b.png"),
            "https://cdn.a.com/b.png"
        );
    }

    #[test]
    fn clips_long_text() {
        assert_eq!(clip("  a   b  ", 10), "a b");
        assert_eq!(clip("one two three four", 12), "one two…");
    }

    #[test]
    #[ignore = "it visits real pages"]
    fn fetch_real_pages() {
        let dir = tempfile::tempdir().unwrap();
        let folder = Folder::new(dir.path().into());
        for u in [
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://github.com/jlucaso1/whatsapp-rust",
            "https://www.elpais.com",
            "https://es.wikipedia.org/wiki/Tortosa",
            "https://www.rust-lang.org",
        ] {
            match fetch(u, &folder) {
                Ok(card) => println!(
                    "OK {u}\n  {:?}\n  thumbnail={:?} large={:?}",
                    card.preview,
                    card.thumbnail.map(|t| t.len()),
                    card.large_thumbnail
                        .map(|l| (l.data.len(), l.width, l.height)),
                ),
                Err(e) => println!("ERR {u}: {e}"),
            }
        }
    }
}
