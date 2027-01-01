use super::*;

const WEB: &str = "https://a.example/x";

#[test]
fn a_site_is_let_through_for_good_only_from_a_document_the_plugin_never_wrote_in() {
    let room = tempfile::tempdir().unwrap();
    sites::keep(room.path(), "one", "a.example").unwrap();
    let to = Url::parse(WEB).unwrap();
    let shown = |id: &str, stands, talks| {
        to_show(room.path(), id, (&to, stands), talks).map(|one| one.link().unwrap())
    };
    assert!(shown("one", Stands::InADocument, false).is_none());
    let other = shown("two", Stands::InADocument, false).unwrap();
    assert_eq!(
        (other.site.as_deref(), other.own_words),
        (Some("a.example"), false)
    );

    for (stands, talks) in [
        (Stands::InADocument, true),
        (Stands::ItMayHaveWritten, false),
        (Stands::ItMayHaveWritten, true),
        (Stands::InItsText, false),
        (Stands::InItsText, true),
    ] {
        for id in ["one", "two"] {
            let seen = shown(id, stands, talks).unwrap();
            let own_words = stands == Stands::InItsText;
            assert_eq!(
                (seen.site, seen.own_words),
                (None, own_words),
                "{id} {stands:?}"
            );
        }
    }
}

#[test]
fn a_site_let_through_opens_its_plain_pages_and_shows_every_other() {
    let room = tempfile::tempdir().unwrap();
    let passes = |id: &str, to: &str| let_through(room.path(), id, &Url::parse(to).unwrap(), false);
    assert!(!passes("one", WEB));
    sites::keep(room.path(), "one", "a.example").unwrap();

    assert!(passes("one", WEB));
    let key = concat!("https://a.example/", "sk_live_", "abc123def456ghi789jkl");
    for to in [
        "https://a.example/x?what=read",
        "https://a.example/x#read",
        "https://read.a.example/x",
        "https://a.example.evil.example/x",
        key,
    ] {
        assert!(!passes("one", to), "{to}");
    }
    assert!(!passes("two", WEB));
}
