//! The files that the rules read, and how they say what is wrong.

use std::fs;
use std::path::{Path, PathBuf};

/// What the builds leave among the code.
const NOT_OURS: &[&str] = &[
    "bin",
    "obj",
    "Generated",
    "XatCore",
    "xat_coreFFI",
    ".build",
];

pub struct SourceFile {
    /// From the root of the repository, with `/`.
    pub path: String,
    pub text: String,
}

/// The files of these folders whose name ends in one of the endings.
pub fn files(folders: &[&str], endings: &[&str]) -> Vec<SourceFile> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut found = Vec::new();
    for folder in folders {
        let before = found.len();
        collect(root, &root.join(folder), endings, &mut found);
        assert!(found.len() > before, "{folder} has none: has it moved?");
    }
    found
}

fn collect(root: &Path, folder: &Path, endings: &[&str], found: &mut Vec<SourceFile>) {
    let mut entries: Vec<PathBuf> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().unwrap().to_string_lossy();
        if path.is_dir() {
            if !NOT_OURS.contains(&&*name) {
                collect(root, &path, endings, found);
            }
        } else if endings.iter().any(|ending| name.ends_with(ending)) {
            let relative = path.strip_prefix(root).unwrap().to_string_lossy();
            found.push(SourceFile {
                path: relative.replace('\\', "/"),
                text: fs::read_to_string(&path).unwrap(),
            });
        }
    }
}

/// Runs a rule on the files. `advice` says what to do instead.
pub fn check(files: &[SourceFile], rule: impl Fn(&SourceFile) -> Vec<String>, advice: &str) {
    let problems: Vec<String> = files
        .iter()
        .flat_map(|file| {
            let found = rule(file).into_iter();
            found.map(|problem| format!("{}: {problem}", file.path))
        })
        .collect();
    assert!(
        problems.is_empty(),
        "{advice} Convention: docs/code-style.md\n{}",
        problems.join("\n")
    );
}

/// A file of an example.
pub fn example(path: &str, text: &str) -> SourceFile {
    SourceFile {
        path: path.into(),
        text: text.into(),
    }
}

/// The lines with their number, from 1.
pub fn numbered(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.lines().enumerate().map(|(i, line)| (i + 1, line))
}

/// The names in a line of code or of a comment: `use crate::texts` has `use`, `crate` and `texts`.
pub fn names(line: &str) -> impl Iterator<Item = &str> {
    line.split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|name| !name.is_empty())
}
