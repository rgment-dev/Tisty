use super::*;

fn url(said: &str) -> Url {
    Url::parse(said).unwrap()
}

fn site(said: &str, local: bool) -> Given {
    Given {
        site: said.to_owned(),
        local,
        certificate: None,
        only: None,
    }
}

fn kept(private: &Path, all: Vec<Given>) {
    changed(private, "home-board", |now| {
        all.into_iter().try_for_each(|one| keep(now, one))
    })
    .unwrap();
}

#[test]
fn a_site_is_its_scheme_name_and_port_alone() {
    assert_eq!(site_of(&url("http://casa:8123/a?b=1")), "http://casa:8123");
    assert_eq!(
        site_of(&url("https://Example.com:443/")),
        "https://example.com"
    );
}

#[test]
fn only_the_very_scheme_name_and_port_given_are_the_site() {
    let private = tempfile::tempdir().unwrap();
    let at = private.path();
    kept(at, vec![site("http://casa:8123", true)]);
    let of = |said: &str| given(at, "home-board", &url(said));
    assert_eq!(
        of("http://casa:8123/any/path?q=1"),
        Some(site("http://casa:8123", true))
    );
    for other in [
        "https://casa:8123/",
        "http://casa:8124/",
        "http://casa/",
        "http://casa.local:8123/",
        "http://other:8123/",
    ] {
        assert_eq!(of(other), None, "{other}");
    }
    assert_eq!(given(at, "another", &url("http://casa:8123/")), None);
}

#[test]
fn a_site_given_again_replaces_what_was_kept_of_it() {
    let mut all = vec![site("http://casa:8123", true)];
    let again = Given {
        certificate: Some("ab".to_owned()),
        ..site("http://casa:8123", true)
    };
    keep(&mut all, again.clone()).unwrap();
    assert_eq!(all, [again]);
}

#[test]
fn past_the_most_no_new_site_is_kept_and_one_already_there_still_is() {
    let mut all = Vec::new();
    for n in 0..MOST {
        keep(&mut all, site(&format!("http://casa:{}", 8000 + n), true)).unwrap();
    }
    let more = keep(&mut all, site("http://other:1", true));
    assert_eq!(more.map_err(|why| why.code), Err("sitesFull"));
    keep(&mut all, site("http://casa:8000", true)).unwrap();
    assert_eq!(all.len(), MOST);
}

#[test]
fn a_file_that_cannot_be_read_is_never_written_over() {
    let private = tempfile::tempdir().unwrap();
    let kept_at = file(private.path(), "home-board");
    std::fs::create_dir_all(kept_at.parent().unwrap()).unwrap();
    std::fs::write(&kept_at, "torn").unwrap();
    let said = changed(private.path(), "home-board", |all| {
        keep(all, site("http://casa:8123", true))
    });
    assert_eq!(said.map_err(|why| why.code), Err("unwritable"));
    assert_eq!(std::fs::read_to_string(&kept_at).unwrap(), "torn");
    let asked = url("http://casa:8123/");
    assert_eq!(given(private.path(), "home-board", &asked), None);
}

#[test]
fn a_change_that_is_refused_writes_nothing() {
    let private = tempfile::tempdir().unwrap();
    let said: Answer<()> = changed(private.path(), "home-board", |_| {
        Err(Refusal::of("stopped"))
    });
    assert_eq!(said.map_err(|why| why.code), Err("stopped"));
    assert!(!file(private.path(), "home-board").exists());
}

#[test]
fn forgetting_takes_every_site_and_moves_the_turn() {
    let private = tempfile::tempdir().unwrap();
    let at = private.path();
    kept(at, vec![site("http://casa:8123", true)]);
    let before = turn();
    forget(at, "home-board").unwrap();
    assert!(turn() > before);
    assert_eq!(given(at, "home-board", &url("http://casa:8123/")), None);
    forget(at, "home-board").unwrap();
}

#[test]
fn the_sites_are_kept_where_the_paths_say() {
    let paths = tisty_core::paths::Paths::new("data", "config");
    assert_eq!(paths.plugin_given_sites(), paths.private().join(KEPT));
}
