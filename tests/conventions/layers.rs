//! The domain knows nobody, the application knows only the domain, and only `ffi` knows both the
//! application and the adapters.

use crate::repository::{SourceFile, check, example, files, names, numbered};

struct Layer {
    folder: &'static str,
    /// The other parts of the core that it may use.
    uses: &'static [&'static str],
    /// The libraries that it may use. `None` if any.
    libraries: Option<&'static [&'static str]>,
}

const LAYERS: [Layer; 4] = [
    Layer {
        folder: "src/domain",
        uses: &["domain", "texts"],
        libraries: Some(&["emojis"]),
    },
    Layer {
        folder: "src/application",
        uses: &["application", "domain", "texts"],
        libraries: Some(&["async_trait", "chrono", "log", "thiserror", "tokio"]),
    },
    Layer {
        folder: "src/adapters",
        uses: &["adapters", "application", "domain", "texts"],
        libraries: None,
    },
    // What Xat tells about itself, apart from the chats.
    Layer {
        folder: "src/news",
        uses: &["news", "texts"],
        libraries: None,
    },
];
const PARTS: [&str; 6] = ["adapters", "application", "domain", "ffi", "news", "texts"];

/// The names of the libraries of `Cargo.toml`, as the code writes them.
fn libraries() -> Vec<String> {
    let manifest = include_str!("../../Cargo.toml");
    let mut in_dependencies = false;
    let mut found = Vec::new();
    for line in manifest.lines() {
        if line.starts_with('[') {
            in_dependencies = line.ends_with("dependencies]");
        } else if in_dependencies && let Some((name, _)) = line.split_once(" = ") {
            found.push(name.replace('-', "_"));
        }
    }
    found
}

/// The names of a line that start a path or follow `crate` or `super`: `crate::adapters`,
/// `rusqlite::Connection`, `use tokio`.
fn origins(code: &str) -> impl Iterator<Item = &str> {
    let mut before = "";
    names(code).filter(move |name| {
        let is_from_core = ["crate", "super"].contains(&before);
        let is_first = !code.contains(&format!("::{name}"));
        let is_path = code.contains(&format!("{name}::")) || before == "use";
        before = name;
        is_from_core || (is_first && is_path)
    })
}

fn strangers(file: &SourceFile, layer: &Layer, libraries: &[String]) -> Vec<String> {
    let is_stranger = |name: &str| {
        let is_part = PARTS.contains(&name) && !layer.uses.contains(&name);
        let is_library = libraries.iter().any(|library| library == name)
            && layer
                .libraries
                .is_some_and(|allowed| !allowed.contains(&name));
        is_part || is_library
    };
    let mut found = Vec::new();
    for (number, line) in numbered(&file.text) {
        let code = line.split("//").next().unwrap_or_default();
        let strangers = origins(code).filter(|name| is_stranger(name));
        found.extend(strangers.map(|name| format!("line {number} uses `{name}`")));
    }
    found
}

#[test]
fn each_layer_uses_only_the_ones_inside_it() {
    let libraries = libraries();
    for layer in &LAYERS {
        check(
            &files(&[layer.folder], &[".rs"]),
            |file| strangers(file, layer, &libraries),
            "What a layer needs from outside is a trait in src/application/ports, and an adapter implements it.",
        );
    }
}

#[test]
fn a_stranger_is_found() {
    let libraries = libraries();
    let [domain, application, adapters, _] = &LAYERS;
    let of = |layer, line| strangers(&example("a.rs", line), layer, &libraries);
    assert_eq!(
        of(domain, "use crate::application::State;"),
        ["line 1 uses `application`"]
    );
    assert_eq!(
        of(domain, "\nlet x = serde_json::Value::Null;"),
        ["line 2 uses `serde_json`"]
    );
    assert_eq!(
        of(application, "use super::super::adapters::web;"),
        ["line 1 uses `adapters`"]
    );
    assert_eq!(
        of(application, "use whatsapp_rust::Client;"),
        ["line 1 uses `whatsapp_rust`"]
    );
    assert_eq!(of(adapters, "use crate::ffi::Core;"), ["line 1 uses `ffi`"]);
}

#[test]
fn a_neighbour_is_not_a_stranger() {
    let libraries = libraries();
    let [domain, application, adapters, _] = &LAYERS;
    let of = |layer, line| strangers(&example("a.rs", line), layer, &libraries);
    assert!(of(domain, "use crate::texts::localized; // not adapters::web").is_empty());
    assert!(
        of(
            application,
            "let domain = tokio::time::sleep(crate::domain::PAUSE);"
        )
        .is_empty()
    );
    assert!(
        of(
            adapters,
            "use rusqlite::Connection; use std::ffi::OsString;"
        )
        .is_empty()
    );
}
