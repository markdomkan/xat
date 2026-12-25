//! The little of HTML that a preview needs.

use std::collections::HashMap;

/// What the head of a page says about it.
pub struct Page {
    /// `<meta property|name="…" content="…">`: the first value of each key, in lowercase.
    meta: HashMap<String, String>,
    pub title: String,
}

impl Page {
    pub fn parse(html: &str) -> Self {
        // Lowercasing only ASCII keeps the positions.
        let lower = html.to_ascii_lowercase();
        let mut meta = HashMap::new();
        for (start, tag) in lower.match_indices("<meta") {
            let attributes = attributes(&html[start + tag.len()..]);
            if let Some((key, content)) = meta_entry(&attributes) {
                meta.entry(key).or_insert(content);
            }
        }
        Self {
            meta,
            title: title(html, &lower).unwrap_or_default(),
        }
    }

    /// The value of the first of these keys that the page has.
    pub fn first(&self, keys: &[&str]) -> Option<&str> {
        keys.iter()
            .find_map(|key| self.meta.get(*key))
            .map(String::as_str)
    }
}

fn title(html: &str, lower: &str) -> Option<String> {
    let tag = lower.find("<title")?;
    let start = tag + lower[tag..].find('>')? + 1;
    let end = start + lower[start..].find("</title")?;
    Some(decode_entities(&html[start..end]).trim().to_string())
}

fn meta_entry(attributes: &HashMap<String, String>) -> Option<(String, String)> {
    let names = ["property", "name", "itemprop"];
    let key = names.iter().find_map(|name| attributes.get(*name))?;
    let content = attributes.get("content")?.trim();
    (!content.is_empty()).then(|| (key.trim().to_ascii_lowercase(), content.to_string()))
}

/// The `name="value"` pairs from just after the name of a tag up to its closing `>`.
fn attributes(mut rest: &str) -> HashMap<String, String> {
    let mut found = HashMap::new();
    // Another tag that only starts the same.
    if !rest.starts_with(is_separator) {
        return found;
    }
    loop {
        rest = rest.trim_start_matches(is_separator);
        if rest.is_empty() || rest.starts_with('>') {
            return found;
        }
        let is_end = |c: char| is_separator(c) || c == '=' || c == '>';
        // An `=` here is part of the name.
        let end = rest[1..].find(is_end).map_or(rest.len(), |i| i + 1);
        let name = rest[..end].to_ascii_lowercase();
        rest = rest[end..].trim_start();
        if let Some(after) = rest.strip_prefix('=') {
            let (value, after) = attribute_value(after.trim_start());
            found.insert(name, decode_entities(value));
            rest = after;
        }
    }
}

fn is_separator(c: char) -> bool {
    c.is_ascii_whitespace() || c == '/'
}

/// The value at the start, with or without quotes, and what follows it.
fn attribute_value(text: &str) -> (&str, &str) {
    for quote in ['"', '\''] {
        if let Some(quoted) = text.strip_prefix(quote) {
            return quoted.split_once(quote).unwrap_or((quoted, ""));
        }
    }
    let end = text.find(|c: char| c.is_ascii_whitespace() || c == '>');
    text.split_at(end.unwrap_or(text.len()))
}

fn decode_entities(text: &str) -> String {
    let mut parts = text.split('&');
    let mut decoded = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let entity = part
            .split_once(';')
            .and_then(|(name, after)| Some((entity(name)?, after)));
        match entity {
            Some((character, after)) => {
                decoded.push(character);
                decoded.push_str(after);
            }
            None => {
                decoded.push('&');
                decoded.push_str(part);
            }
        }
    }
    decoded
}

/// The character of `&name;`. Only the ones that every page can need.
fn entity(name: &str) -> Option<char> {
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        "nbsp" => Some(' '),
        _ => {
            let code = name.strip_prefix('#')?;
            let hexadecimal = code.strip_prefix(['x', 'X']);
            let code = match hexadecimal {
                Some(code) => u32::from_str_radix(code, 16),
                None => code.parse(),
            };
            char::from_u32(code.ok()?)
        }
    }
}
