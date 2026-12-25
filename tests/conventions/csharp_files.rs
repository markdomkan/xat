//! In C#, each type has its own file with its name, and the comments of documentation are XML: the
//! editor shows nothing of the others.

use crate::repository::{SourceFile, check, example, files, numbered};

const KINDS: &[&str] = &["class", "struct", "interface", "enum", "record", "delegate"];

/// The name of the type that the line declares, out of any other type.
fn declared(line: &str) -> Option<&str> {
    if line.starts_with([' ', '/', '[', '{', '}']) {
        return None;
    }
    let mut words = line
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .skip_while(|word| !KINDS.contains(word))
        .skip_while(|word| KINDS.contains(word));
    words.next()
}

fn misplaced_types(file: &SourceFile) -> Vec<String> {
    let name = file.path.rsplit('/').next().unwrap_or_default();
    let expected = name.split('.').next().unwrap_or_default();
    let types = file.text.lines().filter_map(declared);
    types
        .filter(|name| *name != expected)
        .map(|name| format!("`{name}` goes in {name}.cs"))
        .collect()
}

fn plain_comments(file: &SourceFile) -> Vec<String> {
    let mut found = Vec::new();
    let mut is_inside = false;
    for (number, line) in numbered(&file.text) {
        let Some(comment) = line.trim_start().strip_prefix("///") else {
            is_inside = false;
            continue;
        };
        if !is_inside && !comment.trim_start().starts_with('<') {
            found.push(format!("line {number} is not XML"));
        }
        is_inside = true;
    }
    found
}

#[test]
fn each_type_has_its_file() {
    check(
        &files(&["windows"], &[".cs"]),
        misplaced_types,
        "One type for each file, with its name.",
    );
}

#[test]
fn the_documentation_is_xml() {
    check(
        &files(&["windows"], &[".cs"]),
        plain_comments,
        "Write `/// <summary>…</summary>`.",
    );
}

#[test]
fn a_second_type_is_found() {
    let two =
        "public sealed class Main(int a)\n{\n    class Inside;\n}\n\nrecord struct Other(int A);";
    let of = |path| misplaced_types(&example(path, two));
    assert_eq!(of("windows/Main.cs"), ["`Other` goes in Other.cs"]);
    assert_eq!(of("windows/Other.xaml.cs"), ["`Main` goes in Main.cs"]);
}

#[test]
fn a_comment_without_xml_is_found() {
    let of = |text| plain_comments(&example("a.cs", text));
    assert_eq!(of("int a;\n    /// What it is."), ["line 2 is not XML"]);
    assert!(of("/// <summary>\n/// What it is.\n/// </summary>\n// A note.").is_empty());
}
