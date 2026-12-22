//! Link previews for outgoing messages. WhatsApp builds them on the sender's device:
//! it fetches the page, reads its Open Graph tags and attaches title, description and
//! thumbnails to the message, so receivers never contact the site. Xat does the same.

use crate::store::{media_dir, safe_name};
use std::collections::HashMap;
use std::io::Read;
use std::sync::Arc;
use std::time::Duration;

/// Sites serve their Open Graph tags (and skip cookie walls) for WhatsApp's own fetcher.
const USER_AGENT: &str = "WhatsApp/2.24.6.77 A";
/// Enough for the `<head>` of almost any page.
const MAX_HTML: u64 = 768 * 1024;
const MAX_IMAGE: u64 = 8 * 1024 * 1024;

/// A preview ready to attach to a message.
#[derive(Debug, Clone)]
pub struct Fetched {
    /// The link as it appears in the text.
    pub matched: String,
    pub title: String,
    pub description: String,
    /// Small JPEG sent inside the message (`jpeg_thumbnail`).
    pub thumb: Option<Vec<u8>>,
    /// Larger JPEG uploaded separately (`thumbnail_direct_path`), with its size.
    pub hq: Option<(Vec<u8>, u32, u32)>,
    /// The best thumbnail on disk, for the composer and the local copy of the message.
    pub thumb_path: Option<String>,
    /// The image is landscape (shown as a banner).
    pub wide: bool,
}

#[derive(Debug, Clone)]
pub enum Preview {
    Loading,
    Ready(Arc<Fetched>),
    /// The page could not be read or has nothing to show; the link is sent as plain text.
    None,
}

/// The first web link in `text`, exactly as written.
pub fn first_link(text: &str) -> Option<&str> {
    for word in text.split_whitespace() {
        let w = word.trim_start_matches(['(', '<', '[', '"', '\'', '¡', '¿', '«']);
        let lower = w.to_ascii_lowercase();
        if !(lower.starts_with("http://")
            || lower.starts_with("https://")
            || lower.starts_with("www."))
        {
            continue;
        }
        let mut w =
            w.trim_end_matches(['.', ',', ';', ':', '!', '?', ']', '>', '"', '\'', '…', '»']);
        // Keep the `)` of links like Wikipedia's `Foo_(bar)`, drop one that closes the sentence.
        while w.ends_with(')') && w.matches('(').count() < w.matches(')').count() {
            w = w[..w.len() - 1].trim_end_matches(['.', ',', ';', ':', '!', '?']);
        }
        let host = w
            .split("://")
            .last()
            .unwrap_or_default()
            .split(['/', '?', '#'])
            .next()
            .unwrap_or_default();
        if host.len() > 3 && host.contains('.') && !host.ends_with('.') && !host.starts_with('.') {
            return Some(w);
        }
    }
    None
}

/// `www.example.com` → `https://www.example.com`.
pub fn absolute(link: &str) -> String {
    if link.contains("://") {
        link.to_string()
    } else {
        format!("https://{link}")
    }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(8)))
        .max_redirects(5)
        .user_agent(USER_AGENT)
        .build()
        .into()
}

/// Fetch the page behind `matched` and build its preview. Blocking.
pub fn fetch(matched: &str) -> anyhow::Result<Fetched> {
    let agent = agent();
    let url = absolute(matched).replace(' ', "%20");
    let resp = agent
        .get(&url)
        .header("Accept", "text/html,application/xhtml+xml;q=0.9,*/*;q=0.5")
        .header("Accept-Language", "es-ES,es;q=0.9,en;q=0.8")
        .call()?;
    let final_url = ureq::ResponseExt::get_uri(&resp).to_string();
    let ctype = resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !ctype.is_empty() && !ctype.contains("html") {
        anyhow::bail!("not a web page ({ctype})");
    }
    let mut buf = Vec::new();
    resp.into_body()
        .into_reader()
        .take(MAX_HTML)
        .read_to_end(&mut buf)?;
    let html = String::from_utf8_lossy(&buf);
    let page = Page::parse(&html);

    let title = clip(
        &page
            .first(&["og:title", "twitter:title"])
            .unwrap_or_else(|| page.title.clone()),
        200,
    );
    let description = clip(
        &page
            .first(&["og:description", "twitter:description", "description"])
            .unwrap_or_default(),
        300,
    );
    if title.is_empty() && description.is_empty() {
        anyhow::bail!("the page has no title or description");
    }
    let image = page.first(&[
        "og:image:secure_url",
        "og:image",
        "og:image:url",
        "twitter:image",
        "twitter:image:src",
    ]);
    let images = image.and_then(|i| match thumbnails(&agent, &resolve(&final_url, &i)) {
        Ok(t) => Some(t),
        Err(e) => {
            log::debug!("preview image for {matched}: {e}");
            None
        }
    });
    let (thumb, hq, wide) = match images {
        Some(t) => (Some(t.small), Some(t.large), t.wide),
        None => (None, None, false),
    };
    let thumb_path = hq
        .as_ref()
        .map(|h| &h.0)
        .or(thumb.as_ref())
        .and_then(|bytes| {
            let path = media_dir().join(format!(
                "preview-{}.jpg",
                safe_name(&format!("{:016x}", fnv(matched)))
            ));
            std::fs::write(&path, bytes).ok()?;
            Some(path.to_string_lossy().into_owned())
        });
    Ok(Fetched {
        matched: matched.to_string(),
        title,
        description,
        thumb,
        hq,
        thumb_path,
        wide,
    })
}

/// The page image in the two sizes a message carries.
struct Thumbnails {
    /// Inline JPEG.
    small: Vec<u8>,
    /// JPEG to upload, with its width and height.
    large: (Vec<u8>, u32, u32),
    /// Landscape: shown as a banner above the title.
    wide: bool,
}

/// Download the page image and make the inline and the uploaded thumbnails.
fn thumbnails(agent: &ureq::Agent, url: &str) -> anyhow::Result<Thumbnails> {
    let resp = agent.get(&url.replace(' ', "%20")).call()?;
    let mut bytes = Vec::new();
    resp.into_body()
        .into_reader()
        .take(MAX_IMAGE)
        .read_to_end(&mut bytes)?;
    let img = image::load_from_memory(&bytes)?;
    // Skip favicons and tracking pixels.
    if img.width() < 64 || img.height() < 64 {
        anyhow::bail!("image too small");
    }
    let wide = img.width() * 10 >= img.height() * 13;
    let small = jpeg(&img.thumbnail(300, 300), 60)?;
    let big = img.thumbnail(720, 720);
    let (w, h) = (big.width(), big.height());
    Ok(Thumbnails {
        small,
        large: (jpeg(&big, 75)?, w, h),
        wide,
    })
}

fn jpeg(img: &image::DynamicImage, quality: u8) -> anyhow::Result<Vec<u8>> {
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality)
        .encode_image(&img.to_rgb8())?;
    Ok(out)
}

fn fnv(s: &str) -> u64 {
    s.bytes().fold(1469598103934665603u64, |h, b| {
        (h ^ b as u64).wrapping_mul(1099511628211)
    })
}

/// At most `max` characters, cut at a word when possible.
fn clip(s: &str, max: usize) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() <= max {
        return s;
    }
    let cut: String = s.chars().take(max).collect();
    let cut = match cut.rfind(' ') {
        Some(i) if i > max / 2 => &cut[..i],
        _ => &cut[..],
    };
    format!("{}…", cut.trim_end_matches([',', '.', ';', ':', ' ']))
}

/// Resolve `rel` (as found in the page) against the page's final URL.
fn resolve(base: &str, rel: &str) -> String {
    let rel = rel.trim();
    let lower = rel.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return rel.to_string();
    }
    let (scheme, rest) = base.split_once("://").unwrap_or(("https", base));
    if let Some(r) = rel.strip_prefix("//") {
        return format!("{scheme}://{r}");
    }
    let host_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let origin = format!("{scheme}://{}", &rest[..host_end]);
    if rel.starts_with('/') {
        return format!("{origin}{rel}");
    }
    let path = rest[host_end..].split(['?', '#']).next().unwrap_or("");
    let dir = path.rfind('/').map_or("/", |i| &path[..=i]);
    format!("{origin}{dir}{rel}")
}

/// The parts of an HTML page a preview needs.
struct Page {
    /// `<meta property|name="…" content="…">`, first value per key (lowercase keys).
    meta: HashMap<String, String>,
    title: String,
}

impl Page {
    fn parse(html: &str) -> Page {
        // ASCII lowercasing keeps byte offsets valid for slicing `html`.
        let lower = html.to_ascii_lowercase();
        let mut meta = HashMap::new();
        let mut pos = 0;
        while let Some(i) = lower[pos..].find("<meta") {
            let start = pos + i + "<meta".len();
            if !lower
                .as_bytes()
                .get(start)
                .is_some_and(|b| b.is_ascii_whitespace())
            {
                pos = start;
                continue;
            }
            let (attrs, used) = attributes(&html[start..]);
            pos = start + used;
            let key = attrs
                .get("property")
                .or_else(|| attrs.get("name"))
                .or_else(|| attrs.get("itemprop"));
            if let (Some(k), Some(c)) = (key, attrs.get("content"))
                && !c.trim().is_empty()
            {
                meta.entry(k.trim().to_ascii_lowercase())
                    .or_insert_with(|| c.trim().to_string());
            }
            // Everything a preview needs is in the head.
            if lower[pos..].trim_start().starts_with("</head") {
                break;
            }
        }
        let title = lower
            .find("<title")
            .and_then(|i| lower[i..].find('>').map(|j| i + j + 1))
            .and_then(|s| {
                lower[s..]
                    .find("</title")
                    .map(|e| decode_entities(&html[s..s + e]))
            })
            .unwrap_or_default();
        Page {
            meta,
            title: title.trim().to_string(),
        }
    }

    fn first(&self, keys: &[&str]) -> Option<String> {
        keys.iter().find_map(|k| self.meta.get(*k).cloned())
    }
}

/// Parse `name="value"` pairs from just after a tag name up to its closing `>`.
/// Returns them and the byte length consumed (past the `>`).
fn attributes(s: &str) -> (HashMap<String, String>, usize) {
    let b = s.as_bytes();
    let mut i = 0;
    let mut out = HashMap::new();
    loop {
        while i < b.len() && (b[i].is_ascii_whitespace() || b[i] == b'/') {
            i += 1;
        }
        if i >= b.len() {
            return (out, i);
        }
        if b[i] == b'>' {
            return (out, i + 1);
        }
        let name_start = i;
        while i < b.len() && !b[i].is_ascii_whitespace() && !matches!(b[i], b'=' | b'>' | b'/') {
            i += 1;
        }
        let name = s[name_start..i].to_ascii_lowercase();
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < b.len() && b[i] == b'=' {
            i += 1;
            while i < b.len() && b[i].is_ascii_whitespace() {
                i += 1;
            }
            let value = if i < b.len() && (b[i] == b'"' || b[i] == b'\'') {
                let q = b[i];
                i += 1;
                let start = i;
                while i < b.len() && b[i] != q {
                    i += 1;
                }
                let v = &s[start..i];
                i = (i + 1).min(b.len());
                v
            } else {
                let start = i;
                while i < b.len() && !b[i].is_ascii_whitespace() && b[i] != b'>' {
                    i += 1;
                }
                &s[start..i]
            };
            out.insert(name, decode_entities(value));
        }
    }
}

fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let end = tail
            .char_indices()
            .take(12)
            .find(|(_, c)| *c == ';')
            .map(|(j, _)| j);
        if let Some(end) = end {
            let ent = &tail[1..end];
            let ch = match ent {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                    u32::from_str_radix(&ent[2..], 16)
                        .ok()
                        .and_then(char::from_u32)
                }
                _ if ent.starts_with('#') => ent[1..].parse().ok().and_then(char::from_u32),
                _ => None,
            };
            if let Some(c) = ch {
                out.push(c);
                rest = &tail[end + 1..];
                continue;
            }
        }
        out.push('&');
        rest = &tail[1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_links() {
        assert_eq!(
            first_link("mira https://example.com/a?b=1."),
            Some("https://example.com/a?b=1")
        );
        assert_eq!(first_link("(www.rust-lang.org)"), Some("www.rust-lang.org"));
        assert_eq!(
            first_link("https://en.wikipedia.org/wiki/Rust_(language)"),
            Some("https://en.wikipedia.org/wiki/Rust_(language)")
        );
        assert_eq!(
            first_link("ver https://es.wikipedia.org/wiki/X_(y))."),
            Some("https://es.wikipedia.org/wiki/X_(y)")
        );
        assert_eq!(first_link("https://exa"), None);
        assert_eq!(first_link("hola, ¿qué tal?"), None);
    }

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
            resolve("https://a.com/x/y.html", &p.first(&["og:image"]).unwrap()),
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
}

#[cfg(test)]
mod live {
    #[test]
    #[ignore]
    fn fetch_real_pages() {
        for u in [
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://github.com/jlucaso1/whatsapp-rust",
            "https://www.elpais.com",
            "https://es.wikipedia.org/wiki/Tortosa",
            "https://www.rust-lang.org",
        ] {
            match super::fetch(u) {
                Ok(f) => println!(
                    "OK {u}\n  title={:?}\n  desc={:?}\n  thumb={:?} hq={:?} wide={}",
                    f.title,
                    f.description,
                    f.thumb.as_ref().map(|t| t.len()),
                    f.hq.as_ref().map(|h| (h.0.len(), h.1, h.2)),
                    f.wide
                ),
                Err(e) => println!("ERR {u}: {e}"),
            }
        }
    }
}
