//! Links written in a message.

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
}
