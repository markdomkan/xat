//! The code holds nothing that only serves to test it. Rust has its unit tests at the end of each
//! file, as is usual there; the rest is in the folders of the tests.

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
const UNIT_TESTS: &str = "#[cfg(test)]\nmod tests {\n";

/// The code of a Rust file without its unit tests, which go last in a module of their own.
fn without_unit_tests(text: &str) -> &str {
    let Some((code, tests)) = text.split_once(UNIT_TESTS) else {
        return text;
    };
    let is_last = tests
        .split_once("\n}\n")
        .is_some_and(|(_, rest)| rest.is_empty());
    if is_last { code } else { text }
}

/// `src/lib.rs` brings what the unit tests share from the folder of the tests.
fn is_brought_from_tests(attribute: &str, next: Option<&str>) -> bool {
    attribute.trim() == "#[cfg(test)]"
        && next.is_some_and(|line| line.starts_with("#[path = \"") && line.contains("../tests/"))
}

fn is_double(name: &str) -> bool {
    let rest = DOUBLES.iter().find_map(|double| name.strip_prefix(double));
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_uppercase))
}

fn testing_code(file: &SourceFile) -> Vec<String> {
    let code = without_unit_tests(&file.text);
    let mut found = Vec::new();
    for (number, line) in numbered(code) {
        let next = code.lines().nth(number);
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
        "Move it to the unit tests of the file, tests/support, macos/Tests or windows/Xat.Tests.",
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
fn the_unit_tests_go_last() {
    let tests = "#[cfg(test)]\nmod tests {\n    #[test]\n    fn works() {}\n}\n";
    let of = |text: String| testing_code(&example("a.rs", &text));
    assert!(of(format!("fn work() {{}}\n\n{tests}")).is_empty());
    assert_eq!(
        of(format!("{tests}\nfn work() {{}}\n")),
        ["line 1 is only for the tests", "line 3 is a test"]
    );
}

#[test]
fn what_comes_from_the_folder_of_the_tests_is_right() {
    let brought = "#[cfg(test)]\n#[path = \"../tests/support/mod.rs\"]\nmod testing;";
    assert!(testing_code(&example("a.rs", brought)).is_empty());
    assert!(testing_code(&example("a.rs", "let mocking = Stubborn;")).is_empty());
}
