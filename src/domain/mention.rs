//! People tagged with `@` in a message. The text has `@` and a tag that says who
//! it is, and the people are listed apart; the apps show and type their names.

/// A person tagged in a message, with the name the text shows after the `@`.
#[derive(Debug, Clone, PartialEq)]
pub struct Mention {
    pub id: String,
    /// What the text that is sent has after the `@`.
    pub tag: String,
    pub name: String,
}

/// Longest text after an `@` that is still taken as someone's name being typed.
const MAX_QUERY: usize = 30;

/// `text` as it is shown: every `@tag` of the mentioned people becomes `@name`.
pub fn decode(text: &str, mentions: &[Mention]) -> String {
    let tags = mentions.iter().map(|m| (m.tag.clone(), m.name.as_str()));
    replace_tags(text, tags.collect(), false)
}

/// `text` as it is sent, from the people picked while writing it: every `@name` becomes
/// `@tag`. Returns it with the ids of those still in it.
pub fn encode(text: &str, picked: &[Mention]) -> (String, Vec<String>) {
    let tags = picked
        .iter()
        .map(|m| (m.name.clone(), m.tag.as_str()))
        .collect();
    let text = replace_tags(text, tags, true);
    let mut ids: Vec<String> = Vec::new();
    for m in picked {
        if find_tag(&text, m.tag.as_str()) && !ids.contains(&m.id) {
            ids.push(m.id.clone());
        }
    }
    (text, ids)
}

/// Whether `rest` starts with `tag` and no more of a word follows it.
fn starts_with_word(rest: &str, tag: &str) -> bool {
    rest.strip_prefix(tag)
        .is_some_and(|after| !after.starts_with(char::is_alphanumeric))
}

fn find_tag(text: &str, tag: &str) -> bool {
    text.match_indices('@')
        .any(|(i, _)| starts_with_word(&text[i + 1..], tag))
}

/// Replaces each `@from` with `@to`, trying the longest first. With `in_order`, two people with
/// the same `from` take its appearances one after the other, and the last one takes the rest.
fn replace_tags(text: &str, mut tags: Vec<(String, &str)>, in_order: bool) -> String {
    tags.retain(|(from, _)| !from.is_empty());
    tags.sort_by_key(|(from, _)| std::cmp::Reverse(from.len()));
    let mut out = String::new();
    let mut parts = text.split('@');
    out.push_str(parts.next().unwrap_or_default());
    for part in parts {
        out.push('@');
        let found = tags
            .iter()
            .position(|(from, _)| starts_with_word(part, from));
        let Some(i) = found else {
            out.push_str(part);
            continue;
        };
        let (from, to) = (tags[i].0.clone(), tags[i].1);
        out.push_str(to);
        out.push_str(&part[from.len()..]);
        if in_order && tags.iter().filter(|(other, _)| *other == from).count() > 1 {
            tags.remove(i);
        }
    }
    out
}

/// The name being typed after an `@`, right before the cursor, and where that `@` is.
/// `cursor` and the returned position count UTF-16 units, like the text boxes of the apps.
pub fn typed_mention(text: &str, cursor: usize) -> Option<(usize, String)> {
    let mut units = 0;
    let mut end = text.len();
    for (i, c) in text.char_indices() {
        if units >= cursor {
            end = i;
            break;
        }
        units += c.len_utf16();
    }
    let before = &text[..end];
    let at = before.rfind('@')?;
    let query = &before[at + 1..];
    let starts_a_word = before[..at]
        .chars()
        .next_back()
        .is_none_or(|c| !c.is_alphanumeric());
    if !starts_a_word
        || query.starts_with(char::is_whitespace)
        || query.contains(['\n', '\r'])
        || query.chars().count() > MAX_QUERY
    {
        return None;
    }
    Some((before[..at].encode_utf16().count(), query.to_string()))
}

/// Lowercase and without the accents of Latin letters, so "nuria" finds "Núria".
fn plain(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            _ => c,
        })
        .collect()
}

/// Whether what is typed after the `@` can be this person: the start of their name, of one of
/// its words, or some digits of their number.
pub fn matches(name: &str, number: &str, query: &str) -> bool {
    let (name, query) = (plain(name), plain(query));
    name.starts_with(&query)
        || name.split_whitespace().any(|word| word.starts_with(&query))
        || (!query.is_empty()
            && query.chars().all(|c| c.is_ascii_digit())
            && number.contains(&query))
}

#[cfg(test)]
#[path = "../../tests/unit/domain/mention.rs"]
mod tests;
