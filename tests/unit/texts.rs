use super::*;

const LANGUAGES: [Language; 3] = [Language::English, Language::Spanish, Language::Catalan];

#[test]
fn every_language_has_each_text_with_its_placeholder() {
    for &key in TextKey::ALL {
        let holes = key.in_language(Language::English).matches("{}").count();
        assert!(holes <= 1, "{key:?}: localized_with fills only one");
        for language in LANGUAGES {
            let text = key.in_language(language);
            assert!(!text.trim().is_empty(), "{key:?} {language:?}");
            assert_eq!(text.matches("{}").count(), holes, "{key:?} {language:?}");
        }
    }
}

#[test]
fn the_language_comes_from_the_locale_and_english_is_the_fallback() {
    assert_eq!(Language::of("ca-ES"), Language::Catalan);
    assert_eq!(Language::of("es_419"), Language::Spanish);
    assert_eq!(Language::of("ES"), Language::Spanish);
    assert_eq!(Language::of("fr-FR"), Language::English);
    assert_eq!(Language::of(""), Language::English);
}

#[test]
fn saved_notices_are_read_in_the_language_of_the_app() {
    let waiting = TextKey::WaitingForMessage.in_language(Language::English);
    assert_eq!(
        shown_in(Language::Spanish, waiting),
        "⏳ Esperando este mensaje. Puede tardar un poco."
    );
    assert_eq!(
        shown_in(Language::Catalan, "hello\n⚠ Not sent: offline"),
        "hello\n⚠ No enviat: offline"
    );
    assert_eq!(
        shown_in(Language::Catalan, "📍 Location here"),
        "📍 Location here"
    );
}
