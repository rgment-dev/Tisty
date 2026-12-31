use super::*;

fn site(address: &str) -> Option<String> {
    plain(&url::Url::parse(address).unwrap())
}

#[test]
fn only_an_address_that_says_which_page_and_nothing_else_has_a_site_to_remember() {
    for (address, host) in [
        ("https://example.com", "example.com"),
        ("http://docs.example.com/a/page.html", "docs.example.com"),
        ("https://EXAMPLE.com:443/x", "example.com"),
    ] {
        assert_eq!(site(address).as_deref(), Some(host), "{address}");
    }
    let long = format!("https://example.com/{}", "a".repeat(LONGEST_PLAIN));
    for address in [
        "https://example.com/?q=1",
        "https://example.com/?",
        "https://example.com/#here",
        "https://example.com/#",
        "https://me@example.com/",
        "https://me:pass@example.com/",
        "https://example.com:8443/",
        "mailto:me@example.com",
        long.as_str(),
    ] {
        assert_eq!(site(address), None, "{address}");
    }
}

#[test]
fn what_is_let_through_is_kept_for_one_plugin_until_it_is_taken_back_or_forgotten() {
    let room = tempfile::tempdir().unwrap();
    let private = room.path();
    let all = |id: &str| always(private, id).into_iter().collect::<Vec<_>>();
    assert!(all("one").is_empty());

    for site in ["b.example", "a.example", "b.example"] {
        keep(private, "one", site).unwrap();
    }
    assert_eq!(all("one"), ["a.example", "b.example"]);
    assert!(all("two").is_empty());

    withdraw(private, "one", "b.example").unwrap();
    assert_eq!(all("one"), ["a.example"]);

    forget(private, "one").unwrap();
    forget(private, "one").unwrap();
    assert!(all("one").is_empty());
}

#[test]
fn a_file_nobody_can_read_lets_nothing_through() {
    let room = tempfile::tempdir().unwrap();
    keep(room.path(), "one", "a.example").unwrap();
    std::fs::write(file(room.path(), "one"), b"[\"a.exam").unwrap();

    assert!(always(room.path(), "one").is_empty());
}

#[test]
fn it_is_kept_where_what_leaves_with_tisty_is_swept() {
    let paths = tisty_core::Paths::new("data", "config");
    let at = file(&paths.private(), "one");
    assert_eq!(at.parent(), Some(paths.plugin_sites().as_path()));
}

#[test]
fn a_damaged_list_of_sites_waits_beside_the_new_one_until_the_plugin_goes() {
    let room = tempfile::tempdir().unwrap();
    let at = file(room.path(), "one");
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(&at, b"[\"a.exam").unwrap();

    keep(room.path(), "one", "b.example").unwrap();
    assert!(always(room.path(), "one").contains("b.example"));
    assert_eq!(std::fs::read(unread(&at)).unwrap(), b"[\"a.exam");

    forget(room.path(), "one").unwrap();
    assert!(!at.exists() && !unread(&at).exists());
}
