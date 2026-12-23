//! The apps take what they show from `src/texts.rs`: a text written in a view would stay in one
//! language.

use std::fs;
use std::path::Path;

/// The name of the app is the same in every language.
const UNTRANSLATED: &str = "Xat";

/// What comes right before a text that the user sees.
const SWIFT: &[&str] = &[
    "Text(",
    "Button(",
    "Label(",
    "TextField(",
    "Toggle(",
    "Menu(",
    "Section(",
    "Picker(",
    "ProgressView(",
    "ContentUnavailableView(",
    "CommandMenu(",
    "confirmationDialog(",
    "alert(",
    "help(",
    "accessibilityLabel(",
    "navigationTitle(",
    "prompt:",
    "message =",
];
const XAML: &[&str] = &[
    "Text=",
    "Content=",
    "Header=",
    "PlaceholderText=",
    "ToolTip=",
    "AutomationProperties.Name=",
    "Title=",
    "Message=",
    "Description=",
    "Label=",
];
const CSHARP: &[&str] = &[
    "Text =",
    "Content =",
    "Title =",
    "Message =",
    "Caption =",
    "ButtonText =",
];

/// The literal texts with letters that follow one of the marks.
fn literals(source: &str, marks: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for mark in marks {
        for (at, _) in source.match_indices(mark) {
            let rest = source[at + mark.len()..].trim_start();
            let Some(rest) = rest.strip_prefix('"') else {
                continue;
            };
            let text = rest.split('"').next().unwrap_or_default();
            // `{x:Bind …}` is not a literal, and `\(…)` only puts a value.
            if text.starts_with('{') || text.starts_with("\\(") || text == UNTRANSLATED {
                continue;
            }
            if text.chars().filter(|c| c.is_alphabetic()).count() > 1 {
                found.push(text.to_string());
            }
        }
    }
    found
}

fn check(folder: &Path, extension: &str, marks: &[&str], problems: &mut Vec<String>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            if !["bin", "obj", "Generated"].contains(&name.as_str()) {
                check(&path, extension, marks, problems);
            }
        } else if name.ends_with(extension) {
            for text in literals(&fs::read_to_string(&path).unwrap(), marks) {
                problems.push(format!("{}: \"{text}\"", path.display()));
            }
        }
    }
}

#[test]
fn the_views_have_no_texts_of_their_own() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut problems = Vec::new();
    check(
        &root.join("macos/Sources/Xat"),
        ".swift",
        SWIFT,
        &mut problems,
    );
    check(&root.join("windows/Xat"), ".xaml", XAML, &mut problems);
    check(&root.join("windows/Xat"), ".cs", CSHARP, &mut problems);
    assert!(
        problems.is_empty(),
        "move these texts to src/texts.rs:\n{}",
        problems.join("\n")
    );
}
