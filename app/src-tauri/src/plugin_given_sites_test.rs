use std::net::TcpListener;

use base64::Engine;
use serde_json::{Value, json};
use tisty_carrier::loopback::Loopback;

use super::*;
use crate::afar::tests::{NAMES_ONE_ABOVE, greeting_with};

fn holding(granted: &[&str]) -> Installed {
    let held: Vec<Value> = granted
        .iter()
        .map(|id| json!({ "id": id, "required": false, "reach": "everything" }))
        .collect();
    let record = json!({
        "id": "home-board", "name": "Home", "version": "1.0.0", "api": "1.1.0",
        "print": "abc", "provenance": "reviewed", "declared": held, "granted": held,
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}

fn read_as(said: &str) -> Option<String> {
    address(said).map(String::from)
}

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

fn judged_as(granted: &[&str], at: &str, side: Side) -> Result<(), &'static str> {
    judged(&holding(granted), &url(at), side).map_err(|why| why.code)
}

fn never() -> bool {
    false
}

fn looked(granted: &[&str], at: &str) -> Result<(Given, bool), &'static str> {
    crate::tls::secure_connections();
    looked_at(&holding(granted), &url(at), &Look::new(&never))
        .map(|(given, _, silent)| (given, silent))
        .map_err(|why| why.code)
}

fn certificate() -> Vec<u8> {
    base64::engine::general_purpose::STANDARD
        .decode(NAMES_ONE_ABOVE)
        .unwrap()
}

fn showing_its_own() -> (String, std::thread::JoinHandle<bool>) {
    let (to, met) = greeting_with(
        rustls::crypto::aws_lc_rs::default_provider(),
        rustls::DEFAULT_VERSIONS,
        certificate(),
    );
    (format!("https://{to}"), met)
}

fn quiet_door(scheme: &str) -> (TcpListener, String) {
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    door.set_nonblocking(true).unwrap();
    let at = format!("{scheme}://{}", door.local_addr().unwrap());
    (door, at)
}

#[test]
fn an_address_at_home_written_without_a_scheme_is_taken_for_http() {
    for (said, read) in [
        ("casa:8123", "http://casa:8123/"),
        ("  nas.local  ", "http://nas.local/"),
        ("router.lan", "http://router.lan/"),
        ("box.home.arpa", "http://box.home.arpa/"),
        ("api.internal", "http://api.internal/"),
        ("192.168.1.5:8080", "http://192.168.1.5:8080/"),
        ("localhost:11434", "http://localhost:11434/"),
        ("[::1]:8080", "http://[::1]:8080/"),
    ] {
        assert_eq!(read_as(said).as_deref(), Some(read), "{said}");
    }
}

#[test]
fn any_other_address_written_without_a_scheme_is_taken_for_https() {
    for (said, read) in [
        ("example.com", "https://example.com/"),
        ("1.1.1.1", "https://1.1.1.1/"),
        ("example.com:8443/a", "https://example.com:8443/a"),
    ] {
        assert_eq!(read_as(said).as_deref(), Some(read), "{said}");
    }
}

#[test]
fn an_address_keeps_its_path_and_query_and_drops_its_fragment() {
    assert_eq!(
        read_as("https://example.com/a/b?c=1&d=2#part").as_deref(),
        Some("https://example.com/a/b?c=1&d=2")
    );
}

#[test]
fn an_address_tisty_connects_to_nothing_of_is_refused() {
    let long = format!("https://example.com/{}", "a".repeat(LONGEST_ADDRESS));
    for said in [
        "",
        "   ",
        long.as_str(),
        "https://user:pass@example.com/",
        "https://user@example.com/",
        "user:pass@casa:8123",
        "http://ipc.localhost/",
        "http://tauri.localhost/",
        "ipc.localhost",
        "https://example.com./",
        "http://casa:0/",
        "casa:0",
        "ftp://example.com/",
        "file:///C:/Windows/win.ini",
        "https://",
        "not an address",
    ] {
        assert_eq!(read_as(said), None, "{said:.60}");
    }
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

#[test]
fn a_site_at_home_needs_the_permission_for_home() {
    let said = judged_as(&[SITE], "http://192.168.1.5/", Side::Home);
    assert_eq!(said, Err("siteAtHome"));
}

#[test]
fn a_site_out_there_needs_the_permission_for_sites() {
    let said = judged_as(&[LOCAL], "https://example.com/", Side::World);
    assert_eq!(said, Err("siteOutside"));
}

#[test]
fn a_site_out_there_is_given_over_https_alone() {
    let said = judged_as(&[SITE], "http://example.com/", Side::World);
    assert_eq!(said, Err("siteNotSecure"));
}

#[test]
fn a_port_tisty_listens_at_is_never_given() {
    let waiting = Loopback::open("Microsoft", false).unwrap();
    let at = format!("http://127.0.0.1:{}/", waiting.port);
    assert_eq!(judged_as(&[LOCAL], &at, Side::Home), Err("siteTistys"));
    drop(waiting);
}

#[test]
fn a_site_that_may_be_given_is_not_refused() {
    assert_eq!(judged_as(&[LOCAL], "http://casa:8123/", Side::Home), Ok(()));
    assert_eq!(
        judged_as(&[SITE], "https://example.com/", Side::World),
        Ok(())
    );
}

#[test]
fn a_plugin_that_may_not_reach_home_has_nothing_at_home_greeted() {
    let (door, at) = quiet_door("https");
    assert_eq!(looked(&[SITE], &at), Err("siteAtHome"));
    assert!(door.accept().is_err());
}

#[test]
fn a_site_at_home_over_plain_http_is_looked_at_without_a_connection() {
    let (door, at) = quiet_door("http");
    let said = looked(&[LOCAL], &format!("{at}/a?b=1"));
    assert_eq!(said, Ok((site(&at, true), false)));
    assert!(door.accept().is_err());
}

#[test]
fn what_is_kept_of_a_server_with_a_certificate_of_its_own_is_its_mark() {
    let (at, met) = showing_its_own();
    let kept = Given {
        certificate: Some(mark_of_it()),
        ..site(&at, true)
    };
    assert_eq!(looked(&[LOCAL], &at), Ok((kept, false)));
    met.join().unwrap();
}

fn mark_of_it() -> String {
    home::mark_of(&certificate())
}

#[test]
fn a_server_at_home_that_does_not_answer_is_told_as_silent() {
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let at = format!("https://127.0.0.1:{port}");
    assert_eq!(looked(&[LOCAL], &at), Ok((site(&at, true), true)));
}

#[test]
fn only_plain_http_that_leaves_this_computer_could_be_read_by_others() {
    for said in [
        "http://192.168.1.5:8123/",
        "http://nas.local/",
        "http://casa/",
    ] {
        assert!(uncovered(&url(said)), "{said}");
    }
    for said in [
        "https://192.168.1.5/",
        "http://localhost:8123/",
        "http://127.0.0.1:8123/",
        "http://[::1]:8123/",
    ] {
        assert!(!uncovered(&url(said)), "{said}");
    }
}

#[test]
fn a_name_of_this_computer_is_held_to_no_address() {
    let said = looked(&[LOCAL], "http://localhost:8123/");
    assert_eq!(said.map(|(given, _)| given.only), Ok(None));
}

#[test]
fn only_a_name_of_the_internet_does_not_sound_like_home() {
    for said in [
        "http://localhost/",
        "http://casa/",
        "http://nas.local/",
        "http://router.lan/",
        "http://box.home.arpa/",
        "http://api.internal/",
        "http://192.168.1.5/",
    ] {
        assert!(sounds_home(&url(said)), "{said}");
    }
    for said in ["http://casa.example.com/", "http://local.example.net/"] {
        assert!(!sounds_home(&url(said)), "{said}");
    }
}

#[test]
fn a_site_given_stands_while_it_leads_where_it_did() {
    let at = url("http://localhost:8123/");
    let held = |only: &str| Given {
        only: Some(vec![only.parse().unwrap()]),
        ..site("http://localhost:8123", true)
    };
    assert!(stands(&at, &site("http://localhost:8123", true), &never));
    assert!(stands(&at, &held("127.0.0.1"), &never));
    assert!(!stands(&at, &held("192.168.77.1"), &never));
    assert!(!stands(&at, &site("http://localhost:8123", false), &never));
}

#[test]
fn a_site_given_that_shows_another_certificate_is_asked_again() {
    crate::tls::secure_connections();
    let (at, met) = showing_its_own();
    let taken = Given {
        certificate: Some("00".repeat(32)),
        ..site(&at, true)
    };
    assert!(!stands(&url(&at), &taken, &never));
    met.join().unwrap();
}

#[test]
fn a_name_that_leads_to_this_computer_is_held_to_it() {
    let found = |ip: &str| Found {
        side: Side::Home,
        addresses: vec![ip.parse().unwrap()],
    };
    for (said, leads, held) in [
        ("http://mybox/", "127.0.0.1", true),
        ("http://mybox.local/", "::1", true),
        ("http://nas.local/", "192.168.1.20", false),
        ("http://localhost/", "127.0.0.1", false),
        ("http://127.0.0.1/", "127.0.0.1", false),
        ("http://casa.example.com/", "192.168.1.20", true),
    ] {
        assert_eq!(is_held(&url(said), &found(leads)), held, "{said}");
    }
}
