use super::*;

#[test]
fn finds_links() {
    assert_eq!(
        first_link("mira https://example.com/a?b=1."),
        Some("https://example.com/a?b=1")
    );
    assert_eq!(first_link("(www.rust-lang.org)"), Some("www.rust-lang.org"));
    assert_eq!(
        first_link("https://en.wikipedia.org/wiki/Rust_(language)"),
        Some("https://en.wikipedia.org/wiki/Rust_(language)")
    );
    assert_eq!(
        first_link("ver https://es.wikipedia.org/wiki/X_(y))."),
        Some("https://es.wikipedia.org/wiki/X_(y)")
    );
    assert_eq!(first_link("https://exa"), None);
    assert_eq!(first_link("hola, ¿qué tal?"), None);
}

#[test]
fn a_link_shows_its_host() {
    let link = "www.Example.com/path?q=1";
    assert_eq!(absolute(link), "https://www.Example.com/path?q=1");
    assert_eq!(absolute("http://a.com"), "http://a.com");
    assert_eq!(host(link), "example.com");
    // The text before "@" is a user name, not the site.
    assert_eq!(host("https://bank.com@evil.com/x"), "evil.com");
}
