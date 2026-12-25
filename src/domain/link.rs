//! Links written in a message.

const OPENING: [char; 8] = ['(', '<', '[', '"', '\'', '¡', '¿', '«'];
const CLOSING: [char; 12] = ['.', ',', ';', ':', '!', '?', ']', '>', '"', '\'', '…', '»'];
const PUNCTUATION: [char; 6] = ['.', ',', ';', ':', '!', '?'];

/// The first web link in `text`, exactly as written.
pub fn first_link(text: &str) -> Option<&str> {
    text.split_whitespace()
        .map(|word| word.trim_start_matches(OPENING))
        .filter(|word| starts_as_link(word))
        .map(without_closing)
        .find(|link| is_site(host_part(link)))
}

fn starts_as_link(word: &str) -> bool {
    let lower = word.to_ascii_lowercase();
    ["http://", "https://", "www."]
        .iter()
        .any(|start| lower.starts_with(start))
}

/// Keeps the `)` of links such as `site.org/Foo_(bar)`, and drops one that closes the sentence.
fn without_closing(word: &str) -> &str {
    let mut link = word.trim_end_matches(CLOSING);
    while link.ends_with(')') && link.matches('(').count() < link.matches(')').count() {
        link = link[..link.len() - 1].trim_end_matches(PUNCTUATION);
    }
    link
}

fn is_site(host: &str) -> bool {
    host.len() > 3 && host.contains('.') && !host.ends_with('.') && !host.starts_with('.')
}

/// What goes between `://` and the path.
fn host_part(link: &str) -> &str {
    let rest = link.split_once("://").map_or(link, |(_, rest)| rest);
    rest.split(['/', '?', '#']).next().unwrap_or_default()
}

/// `www.example.com` → `https://www.example.com`.
pub fn absolute(link: &str) -> String {
    if link.contains("://") {
        link.to_string()
    } else {
        format!("https://{link}")
    }
}

/// The site a link goes to, to show it: `https://www.Example.com/a` → `example.com`.
pub fn host(link: &str) -> String {
    // What comes before an `@` is a user name, not the site.
    let host = host_part(link).rsplit('@').next().unwrap_or_default();
    host.strip_prefix("www.").unwrap_or(host).to_lowercase()
}

#[cfg(test)]
#[path = "../../tests/unit/domain/link.rs"]
mod tests;
