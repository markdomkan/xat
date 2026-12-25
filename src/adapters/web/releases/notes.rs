//! Reads the notes of a release: a summary, then a `###` heading for each section, with a `-` line
//! for each change. They end where the section about installing begins.

use crate::domain::{Change, NewsSection, ReleaseNotes, Version};

const SECTION: &str = "### ";
const CHANGE: &str = "- ";
/// Who reads the notes inside Xat has already installed it.
const INSTALLING: &str = "### Cómo instalarla";

/// None when no change is written yet: a release is created with only the titles of its pull
/// requests.
pub fn parse(version: Version, body: &str) -> Option<ReleaseNotes> {
    let mut summary = Vec::new();
    let mut sections: Vec<NewsSection> = Vec::new();
    let lines = body.lines().map(str::trim);
    for line in lines.take_while(|line| *line != INSTALLING) {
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
    (!sections.is_empty()).then(|| ReleaseNotes {
        version,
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
        detail: without_reference(&plain(detail)),
    }
}

/// Without the marks of the format.
fn plain(text: &str) -> String {
    text.replace("**", "").replace('`', "").trim().to_string()
}

/// Without the pull request that made the change, such as ` (#12)`.
fn without_reference(text: &str) -> String {
    let (end, dot) = match text.strip_suffix('.') {
        Some(rest) => (rest, "."),
        None => (text, ""),
    };
    let reference = end.rsplit_once(" (#").filter(|(_, number)| {
        let digits = number.strip_suffix(')');
        digits.is_some_and(|digits| digits.chars().all(|c| c.is_ascii_digit()))
    });
    match reference {
        Some((before, _)) if before.ends_with('.') => before.to_string(),
        Some((before, _)) => format!("{before}{dot}"),
        None => text.to_string(),
    }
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
        let notes = parse(version(), body).unwrap();
        assert_eq!(notes.summary, "Xat ahora hace más.");
        let change = |subject: &str, detail: &str| Change {
            subject: subject.into(),
            detail: detail.into(),
        };
        let expected = NewsSection {
            title: "Nuevo".into(),
            changes: vec![
                change("Menciones", "escribe @."),
                change("", "Una reacción ya no se pierde"),
            ],
        };
        assert_eq!(notes.sections, [expected]);
    }

    #[test]
    fn a_sentence_that_ends_before_its_reference_keeps_one_dot() {
        assert_eq!(without_reference("Se ve. (#3)."), "Se ve.");
        assert_eq!(without_reference("Con (paréntesis)"), "Con (paréntesis)");
    }

    #[test]
    fn notes_without_changes_are_not_notes() {
        assert_eq!(
            parse(version(), "## What's Changed\n* fix by @someone"),
            None
        );
    }
}
