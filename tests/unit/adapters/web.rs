use super::*;

#[test]
fn parses_open_graph() {
    let html = r#"<html><head><title>Fallback &amp; co</title>
        <meta property="og:title" content="Caf&eacute; &quot;Big&quot; &#8212; ñ">
        <meta name='description' content='Desc > with arrow'/>
        <META PROPERTY=og:image CONTENT=/img/a.png>
        </head><body><meta property="og:title" content="ignored"></body></html>"#;
    let p = Page::parse(html);
    assert_eq!(p.title, "Fallback & co");
    assert_eq!(p.first(&["og:title"]).unwrap(), "Caf&eacute; \"Big\" — ñ");
    assert_eq!(
        p.first(&["og:description", "description"]).unwrap(),
        "Desc > with arrow"
    );
    assert_eq!(
        resolve("https://a.com/x/y.html", p.first(&["og:image"]).unwrap()),
        "https://a.com/img/a.png"
    );
    assert_eq!(
        resolve("https://a.com/x/y.html", "b.png"),
        "https://a.com/x/b.png"
    );
    assert_eq!(
        resolve("https://a.com", "//cdn.a.com/b.png"),
        "https://cdn.a.com/b.png"
    );
}

#[test]
fn clips_long_text() {
    assert_eq!(clip("  a   b  ", 10), "a b");
    assert_eq!(clip("one two three four", 12), "one two…");
}

#[test]
#[ignore = "it visits real pages"]
fn fetch_real_pages() {
    let dir = tempfile::tempdir().unwrap();
    let folder = Folder::new(dir.path().into());
    for u in [
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
        "https://github.com/jlucaso1/whatsapp-rust",
        "https://www.elpais.com",
        "https://es.wikipedia.org/wiki/Tortosa",
        "https://www.rust-lang.org",
    ] {
        match fetch(u, &folder) {
            Ok(card) => println!(
                "OK {u}\n  {:?}\n  thumbnail={:?} large={:?}",
                card.preview,
                card.thumbnail.map(|t| t.len()),
                card.large_thumbnail
                    .map(|l| (l.data.len(), l.width, l.height)),
            ),
            Err(e) => println!("ERR {u}: {e}"),
        }
    }
}
