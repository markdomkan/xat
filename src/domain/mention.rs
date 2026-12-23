//! People tagged with `@` in a message. WhatsApp writes `@` and the user part of their jid in
//! the text (`@34600111222`) and lists the jids apart; the apps show and type their names.

/// A person tagged in a message, with the name the text shows after the `@`.
#[derive(Debug, Clone, PartialEq)]
pub struct Mention {
    pub jid: String,
    pub name: String,
}

/// Longest text after an `@` that is still taken as someone's name being typed.
const MAX_QUERY: usize = 30;

/// "111@lid" -> "111"
fn user_of(jid: &str) -> &str {
    jid.split('@').next().unwrap_or(jid)
}

/// `text` as it is shown: every `@user` of the mentioned people becomes `@name`.
pub fn decode(text: &str, mentions: &[Mention]) -> String {
    let tags = mentions
        .iter()
        .map(|m| (user_of(&m.jid).to_string(), m.name.as_str()));
    replace_tags(text, tags.collect(), false)
}

/// `text` as WhatsApp wants it, from the people picked while writing it: every `@name` becomes
/// `@user`. Returns it with the jids of those still in it.
pub fn encode(text: &str, picked: &[Mention]) -> (String, Vec<String>) {
    let tags = picked
        .iter()
        .map(|m| (m.name.clone(), user_of(&m.jid)))
        .collect();
    let text = replace_tags(text, tags, true);
    let mut jids: Vec<String> = Vec::new();
    for m in picked {
        if find_tag(&text, user_of(&m.jid)) && !jids.contains(&m.jid) {
            jids.push(m.jid.clone());
        }
    }
    (text, jids)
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
mod tests {
    use super::*;

    fn who(jid: &str, name: &str) -> Mention {
        Mention {
            jid: jid.into(),
            name: name.into(),
        }
    }

    #[test]
    fn numbers_are_shown_as_names() {
        let people = [who("111@lid", "Ana"), who("1112@lid", "Berta")];
        assert_eq!(
            decode("@111 and @1112, not @11123", &people),
            "@Ana and @Berta, not @11123"
        );
    }

    #[test]
    fn names_are_sent_as_numbers() {
        let picked = [who("111@lid", "Ana"), who("222@lid", "Ana Garcia")];
        let (text, jids) = encode("@Ana Garcia, @Ana and @Anabel", &picked);
        assert_eq!(text, "@222, @111 and @Anabel");
        assert_eq!(jids, ["111@lid", "222@lid"]);
    }

    #[test]
    fn someone_erased_from_the_text_is_not_mentioned() {
        let (text, jids) = encode("hello", &[who("111@lid", "Ana")]);
        assert_eq!(text, "hello");
        assert!(jids.is_empty());
    }

    #[test]
    fn two_people_with_one_name_keep_their_order() {
        let picked = [who("111@lid", "Ana"), who("222@lid", "Ana")];
        let (text, jids) = encode("@Ana @Ana @Ana", &picked);
        assert_eq!(text, "@111 @222 @222");
        assert_eq!(jids.len(), 2);
    }

    #[test]
    fn the_name_being_typed_is_found() {
        let typed = |text: &str, cursor| typed_mention(text, cursor);
        assert_eq!(typed("@", 1), Some((0, String::new())));
        assert_eq!(typed("hi @an", 6), Some((3, "an".into())));
        assert_eq!(typed("hi @Ana Ga", 10), Some((3, "Ana Ga".into())));
        // The emoji takes two units.
        assert_eq!(typed("🙂 @a tail", 5), Some((3, "a".into())));
        assert_eq!(typed("me@example", 10), None);
        assert_eq!(typed("@ home", 6), None);
        assert_eq!(typed("@a\nb", 4), None);
        assert_eq!(typed("hello", 5), None);
    }

    #[test]
    fn people_are_found_by_any_word_or_by_number() {
        assert!(matches("Núria Puig", "+34600000001", ""));
        assert!(matches("Núria Puig", "+34600000001", "nur"));
        assert!(matches("Núria Puig", "+34600000001", "pu"));
        assert!(matches("Núria Puig", "+34600000001", "núria p"));
        assert!(matches("Núria Puig", "+34600000001", "0001"));
        assert!(!matches("Núria Puig", "+34600000001", "uig"));
    }
}
