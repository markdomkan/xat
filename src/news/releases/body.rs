//! Reads the notes in the text of a release. They are in English: a summary, then a `###` heading
//! for each section, with a `-` line for each change, up to the section about installing. Each
//! translation follows, written the same way, in a `<details>` block named after its language.
//! Releases up to 0.8.0 are in Spanish instead, with the English in a block.

use crate::news::{Change, NewsSection, Notes, ReleaseNotes, Version};
use crate::texts::Language;

const SECTION: &str = "### ";
const CHANGE: &str = "- ";
/// Who reads the notes inside Xat has already installed it.
const INSTALLING: [&str; 2] = ["### How to install", "### Cómo instalarla"];
/// A block that GitHub shows folded, and the line with its name.
const BLOCK: &str = "<details>";
const BLOCK_END: &str = "</details>";
const NAME: &str = "<summary>";
const NAME_END: &str = "</summary>";

/// None when no change is written yet: a release is created with only the titles of its pull
/// requests.
pub fn parse(version: Version, body: &str) -> Option<ReleaseNotes> {
    let mut blocks = body.split(BLOCK);
    let top = written(blocks.next()?)?;
    let mut translations: Vec<_> = blocks.filter_map(translation).collect();
    let english = translations
        .iter()
        .position(|(language, _)| *language == Language::English);
    // English in a block means that the text above it is the Spanish one.
    let fallback = match english {
        Some(block) => {
            let (_, english) = translations.remove(block);
            translations.push((Language::Spanish, top));
            english
        }
        None => top,
    };
    Some(ReleaseNotes {
        version,
        fallback,
        translations,
    })
}

fn translation(block: &str) -> Option<(Language, Notes)> {
    let (content, _) = block.split_once(BLOCK_END)?;
    let (_, content) = content.split_once(NAME)?;
    let (name, text) = content.split_once(NAME_END)?;
    let language = match name.trim() {
        "Català" => Language::Catalan,
        "Castellano" => Language::Spanish,
        "English" => Language::English,
        _ => return None,
    };
    Some((language, written(text)?))
}

/// The notes of one language.
fn written(text: &str) -> Option<Notes> {
    let mut summary = Vec::new();
    let mut sections: Vec<NewsSection> = Vec::new();
    let lines = text.lines().map(str::trim);
    for line in lines.take_while(|line| !INSTALLING.contains(line)) {
        if let Some(title) = line.strip_prefix(SECTION) {
            sections.push(NewsSection {
                title: plain(title),
                changes: Vec::new(),
            });
        } else if let Some(section) = sections.last_mut() {
            section
                .changes
                .extend(line.strip_prefix(CHANGE).map(change));
        } else if !line.is_empty() {
            summary.push(plain(line));
        }
    }
    sections.retain(|section| !section.changes.is_empty());
    (!sections.is_empty()).then(|| Notes {
        summary: summary.join(" "),
        sections,
    })
}

/// `**Subject:** detail (#12).`
fn change(line: &str) -> Change {
    let bold = line
        .strip_prefix("**")
        .and_then(|rest| rest.split_once("**"));
    let (subject, detail) = bold.unwrap_or(("", line));
    Change {
        subject: plain(subject.trim_end_matches(':')),
        detail: capitalized(&without_references(&plain(detail))),
    }
}

/// It is shown on a line of its own, under its subject.
fn capitalized(text: &str) -> String {
    let mut characters = text.chars();
    let first = characters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(characters).collect()
}

/// Without the marks of the format.
fn plain(text: &str) -> String {
    text.replace("**", "").replace('`', "").trim().to_string()
}

/// Without the pull requests that made the change, such as ` (#12)` or ` (#12, #14)`.
fn without_references(text: &str) -> String {
    let mut parts = text.split(" (#");
    let mut clean = parts.next().unwrap_or_default().to_string();
    for part in parts {
        if let Some((_, rest)) = part.split_once(')').filter(|(list, _)| is_reference(list)) {
            // A sentence that ended before its reference already has its dot.
            let rest = match rest.strip_prefix('.') {
                Some(after) if clean.ends_with('.') => after,
                _ => rest,
            };
            clean.push_str(rest);
        } else {
            clean.push_str(" (#");
            clean.push_str(part);
        }
    }
    clean
}

/// The numbers between ` (#` and `)`.
fn is_reference(list: &str) -> bool {
    let is_number = |text: &str| !text.is_empty() && text.chars().all(|c| c.is_ascii_digit());
    list.split(", #").all(is_number)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version() -> Version {
        Version::parse("0.8.0").unwrap()
    }

    #[test]
    fn the_changes_are_read_without_their_format() {
        let body = "Xat ahora hace más.\r\n\r\n### Nuevo\r\n\r\n- **Menciones:** escribe `@` (#91).\r\n\
                    - Una reacción ya no se pierde (#120)\r\n\r\n### Cómo instalarla\r\n\r\n- **macOS:** descarga.";
        let notes = parse(version(), body).unwrap().fallback;
        assert_eq!(notes.summary, "Xat ahora hace más.");
        let change = |subject: &str, detail: &str| Change {
            subject: subject.into(),
            detail: detail.into(),
        };
        let expected = NewsSection {
            title: "Nuevo".into(),
            changes: vec![
                change("Menciones", "Escribe @."),
                change("", "Una reacción ya no se pierde"),
            ],
        };
        assert_eq!(notes.sections, [expected]);
    }

    /// The title of the only section, in each language.
    fn titles(body: &str) -> [String; 3] {
        let notes = parse(version(), body).unwrap();
        [Language::English, Language::Catalan, Language::Spanish].map(|language| {
            let sections = notes.clone().in_language(language).sections;
            sections.into_iter().map(|section| section.title).collect()
        })
    }

    #[test]
    fn each_translation_is_in_its_block() {
        let body = "### New\n- One\n### How to install\n- Download\n\
                    <details>\n<summary>Català</summary>\n\n### Novetats\n- Un\n</details>\n\
                    <details>\n<summary>Castellano</summary>\n\n### Nuevo\n- Uno\n</details>";
        assert_eq!(titles(body), ["New", "Novetats", "Nuevo"]);
        let sections = parse(version(), body).unwrap().fallback.sections;
        assert_eq!(sections.len(), 1);
    }

    #[test]
    fn older_releases_are_in_spanish_with_the_english_in_a_block() {
        let body = "### Nuevo\n- Uno\n### Cómo instalarla\n- Baja\n\
                    <details>\n<summary>Català</summary>\n\n### Novetats\n- Un\n</details>\n\
                    <details>\n<summary>English</summary>\n\n### New\n- One\n</details>";
        assert_eq!(titles(body), ["New", "Novetats", "Nuevo"]);
    }

    #[test]
    fn a_sentence_that_ends_before_its_reference_keeps_one_dot() {
        assert_eq!(without_references("Se ve. (#3)."), "Se ve.");
        assert_eq!(without_references("Se instala (#46, #84)."), "Se instala.");
        assert_eq!(
            without_references("Usa (#151). En Windows no."),
            "Usa. En Windows no."
        );
        assert_eq!(
            without_references("La nota (#a) queda"),
            "La nota (#a) queda"
        );
        assert_eq!(without_references("Con (paréntesis)"), "Con (paréntesis)");
    }

    #[test]
    fn notes_without_changes_are_not_notes() {
        assert_eq!(
            parse(version(), "## What's Changed\n* fix by @someone"),
            None
        );
    }
}
