import XatCore

/// A text in the language of the app. They are all in `src/texts.rs`.
func t(_ key: TextKey) -> String { localized(key: key) }

/// The same, with a value where the text says `{}`.
func t(_ key: TextKey, _ value: String) -> String { localizedWith(key: key, value: value) }
