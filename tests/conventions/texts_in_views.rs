//! The apps take what they show from `src/texts.rs`: a text written in a view would stay in one
//! language.

use crate::repository::{check, files};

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

#[test]
fn the_views_have_no_texts_of_their_own() {
    for (folder, ending, marks) in [
        ("macos/Sources/Xat", ".swift", SWIFT),
        ("windows/Xat", ".xaml", XAML),
        ("windows/Xat", ".cs", CSHARP),
    ] {
        check(
            &files(&[folder], &[ending]),
            |file| literals(&file.text, marks),
            "Move these texts to src/texts.rs.",
        );
    }
}

#[test]
fn a_text_in_a_view_is_found() {
    assert_eq!(literals(r#"Text("Hello")"#, SWIFT), ["Hello"]);
    assert_eq!(literals(r#"<Button Content="Send" />"#, XAML), ["Send"]);
    assert_eq!(
        literals(r#"new Button { Content = "Send" }"#, CSHARP),
        ["Send"]
    );
}

#[test]
fn a_translated_text_is_right() {
    assert!(literals(r#"Text(t(.hello)) Text("\(count)") Text("Xat")"#, SWIFT).is_empty());
    assert!(literals(r#"<Button Content="{x:Bind local:L.Send}" />"#, XAML).is_empty());
}
