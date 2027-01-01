# How the code is written

The official guide of each language, and what this repository adds to it. A rule that a tool can check fails in `scripts/check.sh` and on GitHub, and says `Enforced by`. The others are for whoever writes and reviews.

There are no exceptions in the code: no list of old files, no comment that turns a rule off. If a rule is wrong for this repository, change it here and in its tool.

## All the languages

### One reason to change

A type or a file is about one subject, and changes for one reason. Two pieces of code that look the same but change for different reasons are not duplicated: leave them apart.

**Why**: a change stays in one place, and that place has a name.

### Small functions and files

At most 10 of cyclomatic complexity (paths through a function), 15 of cognitive complexity (how hard it is to follow: nesting counts more), 60 lines and 5 parameters for a function, and 400 lines for a file. In Rust, a file and its unit tests are counted apart. A `match` or a `switch` is one decision however many cases it has, because the compiler checks that none is missing. The tests follow the same limits.

**Why**: what does not fit in the head hides errors. When a limit fails, look for the part that has its own name; do not cut at random.

Enforced by: `scripts/complexity.py`, with [lizard](https://github.com/terryyin/lizard).

### Layers

`src/domain` uses nothing else of Xat, `src/application` uses only the domain, and `src/adapters` uses both. Only `src/ffi` knows the application and the adapters. The three can use `src/texts.rs`: what a chat shows is text, and it has to be in the language of the user. `src/news`, what Xat tells about itself, is apart: it uses only `src/texts.rs`, and only `src/ffi` uses it. The inside uses only libraries that do not touch the outside, and the list is in the rule.

The server of our own chat has the same three layers in `server/src`.

**Why**: another channel, or another database, is a new adapter and nothing more.

Enforced by: `tests/conventions/layers.rs`, and in the server by the `no-restricted-imports` rules of `server/bunfig.toml`.

### Words of each layer

The domain and the application do not name the infrastructure, not even in a comment: no WhatsApp, SQLite or JSON. A person or a chat has an `id`; only the WhatsApp adapter knows what a `jid` is, and the apps do not see it either. A limit that depends on the channel, such as how long a message can be edited, is one of its `Features`.

Enforced by: `tests/conventions/infrastructure_words.rs`.

### Testing code apart

The code holds nothing that only serves to test it: no fakes and no constant for the tests. The tests of Swift and C# are in their own projects. In Rust the unit tests of a file go where the language wants them, at its end, in `#[cfg(test)] mod tests`. The fakes and the tests that every channel must pass are in `tests/support`.

Enforced by: `tests/conventions/testing_code.rs`.

### Names and comments

- A name says what the thing is for its layer, with whole words. Few letters are only for what lives a few lines (`i`, `e`) and for what is in every file and always the same: `ts` (Unix time), `st` (the state), `cx` (the context), `t` in Swift and `L` in C# (the translated texts).
- A comment says why, or what cannot be seen in the code. It does not repeat the line below.
- A number or a text with a meaning is a constant with a name.
- A text that the user sees is in `src/texts.rs`. Enforced by: `tests/conventions/texts_in_views.rs`, and the compiler, which wants the three languages.

## Rust

Guides: [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/), [Rust Style Guide](https://doc.rust-lang.org/style-guide/) and Microsoft's [Pragmatic Rust Guidelines](https://microsoft.github.io/rust-guidelines/).

- A type and its `impl` are in the same file: that is what the language and its library do, and the private fields are only seen there. When a type is about several subjects, each one has its `impl` in a submodule (`chats/naming.rs`, `chats/reads.rs`).
- The domain does not know how it is saved: the adapter has its own records, and converts them naming every field, so the compiler says when a new one is not saved. A name that is already in the files of the users never changes.
- Errors are types with `thiserror` where someone acts on them, and `anyhow` inside an adapter.
- No `unsafe`. Enforced by: `unsafe_code = "forbid"`.
- Enforced by: `rustfmt`, and Clippy with its `pedantic` rules. The ones that are off say why in `Cargo.toml`.

## Swift

Guides: [API Design Guidelines](https://www.swift.org/documentation/api-design-guidelines/) and Apple's advice for [SwiftUI](https://developer.apple.com/documentation/swiftui/declaring-a-custom-view): small views made of others.

- Each part of the window has its `@Observable` model, and `AppModel` only puts them together and says what one changes in the others. A view does not call the core.
- A view that needs a second level of `if` or a long modifier is another view.
- No `!`, `try!` or implicitly unwrapped optionals.
- Enforced by: `swift format lint --strict`, with the rules of `.swift-format`, and the compiler, where a warning is an error.

## C#

Guides: Microsoft's [coding conventions](https://learn.microsoft.com/dotnet/csharp/fundamentals/coding-style/coding-conventions), [names](https://learn.microsoft.com/dotnet/csharp/fundamentals/coding-style/identifier-names) and [design guidelines](https://learn.microsoft.com/dotnet/standard/design-guidelines/).

- Each type has its file with its name. A long file is a type with several subjects: split the type, and not with `partial`, which only hides it. Enforced by: `tests/conventions/csharp_files.rs`.
- `Xat.ViewModels` has the state and the decisions, without WinUI, and each part of the window has its view model. In `Xat`, a view only has what needs WinUI: focus, scrolling, dialogs, menus.
- `async void` is only for the handlers of events. Everything else returns a `Task`.
- What talks to Windows is in `Platform`, and the values of Win32 have the names of its documentation.
- The documentation of a type or a member is XML (`/// <summary>`): the editor shows nothing of the others. Enforced by: `tests/conventions/csharp_files.rs`.
- Enforced by: the analyzers of .NET (`latest-recommended`) and the style of `.editorconfig`, when it compiles. A warning is an error.
- One difference with Microsoft: a `static readonly` field is `PascalCase`, like a constant, and not `s_camelCase`. It is what it is for the reader.

## TypeScript

Only the server of our own chat, in `server`. Guides: the [TypeScript handbook](https://www.typescriptlang.org/docs/handbook/intro.html) and Cloudflare's [best practices of Durable Objects](https://developers.cloudflare.com/durable-objects/best-practices/).

- Files are named in `kebab-case`.
- No `any` and no `!`. What comes from outside is `unknown` until it is checked.
- A test talks to the server only by what travels between it and an app.
- Enforced by: `bun check` with the `strict` options, `bun lint` with its recommended rules, also the ones that need types, and `bun fmt`.
