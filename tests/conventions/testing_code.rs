//! The folders of the code hold nothing that only serves to test it.

use crate::repository::{SourceFile, check, example, files, names, numbered};

const CODE: &[&str] = &[
    "src",
    "macos/Sources",
    "windows/Xat",
    "windows/Xat.ViewModels",
];
/// What the names of the types that stand in for others start with.
const DOUBLES: &[&str] = &["Fake", "Mock", "Stub", "Dummy"];
const TEST_FRAMEWORKS: &[&str] = &[
    "#[test]",
    "::test]",
    "import Testing",
    "import XCTest",
    "VisualStudio.TestTools",
];

/// `#[cfg(test)]` can only bring a file from the folder of the tests.
fn is_brought_from_tests(attribute: &str, next: Option<&str>) -> bool {
    attribute.trim() == "#[cfg(test)]"
        && next.is_some_and(|line| line.starts_with("#[path = \"") && line.contains("../tests/"))
}

fn is_double(name: &str) -> bool {
    let rest = DOUBLES.iter().find_map(|double| name.strip_prefix(double));
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_uppercase))
}

fn testing_code(file: &SourceFile) -> Vec<String> {
    let mut found = Vec::new();
    for (number, line) in numbered(&file.text) {
        let next = file.text.lines().nth(number);
        if line.contains("cfg(test)") && !is_brought_from_tests(line, next) {
            found.push(format!("line {number} is only for the tests"));
        }
        if TEST_FRAMEWORKS.iter().any(|mark| line.contains(mark)) {
            found.push(format!("line {number} is a test"));
        }
        found.extend(
            names(line)
                .filter(|name| is_double(name))
                .map(|name| format!("line {number} has `{name}`")),
        );
    }
    found
}

#[test]
fn the_code_has_nothing_only_for_the_tests() {
    check(
        &files(CODE, &[".rs", ".swift", ".cs"]),
        testing_code,
        "Move it to tests, macos/Tests or windows/Xat.Tests.",
    );
}

#[test]
fn testing_code_is_found() {
    let of = |text| testing_code(&example("a.rs", text));
    assert_eq!(
        of("#[cfg(test)]\nmod tests;"),
        ["line 1 is only for the tests"]
    );
    assert_eq!(
        of("#[cfg(test)]\nconst ALL: u8 = 1;"),
        ["line 1 is only for the tests"]
    );
    assert_eq!(of("#[test]"), ["line 1 is a test"]);
    assert_eq!(of("struct FakeChannel;"), ["line 1 has `FakeChannel`"]);
}

#[test]
fn what_comes_from_the_folder_of_the_tests_is_right() {
    let brought = "#[cfg(test)]\n#[path = \"../tests/unit/a.rs\"]\nmod tests;";
    assert!(testing_code(&example("a.rs", brought)).is_empty());
    assert!(testing_code(&example("a.rs", "let mocking = Stubborn;")).is_empty());
}
