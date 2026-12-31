use std::io::{Error, ErrorKind};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use base64::Engine;
use serde_json::{Value, json};
use tisty_carrier::loopback::Loopback;
use tisty_plugin::bridge::holds;
use tisty_plugin::record::Installed;

use super::super::tests::{asked, dripping, serving};
use super::*;
use crate::afar::tests::{NAMES_ONE_ABOVE, greeting_with};
use crate::plugins::door::pass::testing::pass;

const FINE: &[u8] = b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nfine";

// Only so many requests leave at once, and these share that room with every other test.
fn one_at_a_time() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    crate::tls::secure_connections();
    ONE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn holding(api: &str, held: &[(&str, Value)]) -> Installed {
    let held: Vec<Value> = held
        .iter()
        .map(|(id, reach)| json!({ "id": id, "required": false, "reach": reach }))
        .collect();
    let record = json!({
        "id": "home-board", "name": "Home", "version": "1.0.0", "api": api,
        "print": "abc", "provenance": "reviewed", "declared": held, "granted": held,
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}

fn granted(permissions: &[&str]) -> Installed {
    let held: Vec<(&str, Value)> = permissions
        .iter()
        .map(|id| (*id, json!("everything")))
        .collect();
    holding("1.1.0", &held)
}

fn keeping(sites: &[(&str, bool)]) -> tempfile::TempDir {
    let private = tempfile::tempdir().unwrap();
    let folder = private.path().join("addon-given-sites");
    std::fs::create_dir_all(&folder).unwrap();
    let all: Vec<Value> = sites
        .iter()
        .map(|(site, local)| json!({ "site": site, "local": local }))
        .collect();
    let said = serde_json::to_vec(&all).unwrap();
    std::fs::write(folder.join("home-board.json"), said).unwrap();
    private
}

fn held_to(site: &str, only: &str) -> tempfile::TempDir {
    let private = keeping(&[]);
    let said = json!([{ "site": site, "local": true, "only": [only] }]);
    let file = private.path().join("addon-given-sites/home-board.json");
    std::fs::write(file, said.to_string()).unwrap();
    private
}

fn went(record: &Installed, private: &Path, url: &str) -> Result<Fetched, Refused> {
    let asked = asked(record, &json!({ "url": url })).map_err(|fault| fault.why)?;
    let may = asked.given.expect("a site the person gave");
    reached(asked, may, private, true, &|| false).map(|one| one.said)
}

fn denied(said: Result<Fetched, Refused>) -> bool {
    said.err()
        .is_some_and(|why| Fault::from(why).why == Refused::Denied)
}

fn site(url: &Url) -> String {
    url.origin().ascii_serialization()
}

fn quiet_door() -> (TcpListener, String) {
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    door.set_nonblocking(true).unwrap();
    let at = format!("http://{}", door.local_addr().unwrap());
    (door, at)
}

#[test]
fn a_site_given_at_home_is_reached_on_any_of_its_pages() {
    let _one = one_at_a_time();
    let record = granted(&[LOCAL]);
    assert!(holds(&record, LOCAL));
    let (url, heard) = serving(FINE.to_vec());
    let private = keeping(&[(&site(&url), true)]);

    let said = went(&record, private.path(), url.as_str()).unwrap();

    assert_eq!(said.status, 200);
    assert!(heard.join().unwrap().starts_with("GET /v1 "));
}

#[test]
fn nothing_but_the_very_site_given_is_reached() {
    let _one = one_at_a_time();
    let record = granted(&[LOCAL]);
    let (door, at) = quiet_door();
    let port = door.local_addr().unwrap().port();
    let private = keeping(&[(&at, true)]);
    for url in [
        format!("http://127.0.0.2:{port}/"),
        format!("http://localhost:{port}/"),
        format!("https://127.0.0.1:{port}/"),
        format!("http://user:pass@127.0.0.1:{port}/"),
        "http://127.0.0.1:9/".to_owned(),
    ] {
        assert!(denied(went(&record, private.path(), &url)), "{url}");
    }
    assert!(door.accept().is_err());
}

#[test]
fn a_site_is_reached_only_with_the_permission_for_its_side() {
    let _one = one_at_a_time();
    let (door, at) = quiet_door();
    let private = keeping(&[(&at, true)]);
    let said = went(&granted(&[SITE]), private.path(), &at);
    assert!(denied(said));
    assert!(door.accept().is_err());

    // Given as out there, so only network.site covers it, and it is never sent without https or to this computer.
    let port = door.local_addr().unwrap().port();
    for (given, permission) in [
        (format!("https://127.0.0.1:{port}"), LOCAL),
        (format!("https://127.0.0.1:{port}"), SITE),
        (at.clone(), SITE),
    ] {
        let private = keeping(&[(&given, false)]);
        let said = went(&granted(&[permission]), private.path(), &given);
        assert!(denied(said), "{given} with {permission}");
    }
    assert!(door.accept().is_err());
}

#[test]
fn a_redirect_off_the_site_is_answered_as_itself_and_nobody_else_hears_it() {
    let _one = one_at_a_time();
    let (other, elsewhere) = quiet_door();
    let reply = format!(
        "HTTP/1.1 302 Found\r\nLocation: {elsewhere}/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    );
    let (url, heard) = serving(reply.into_bytes());
    let private = keeping(&[(&site(&url), true), (&elsewhere, true)]);

    let said = went(&granted(&[LOCAL]), private.path(), url.as_str()).unwrap();

    assert_eq!(said.status, 302);
    heard.join().unwrap();
    assert!(other.accept().is_err());
}

#[test]
fn taking_the_site_back_ends_a_call_under_way() {
    let _one = one_at_a_time();
    let (url, heard) = dripping();
    let private = keeping(&[(&site(&url), true)]);
    let folder = private.path().to_owned();
    let taking = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(500));
        sites::forget(&folder, "home-board").unwrap();
    });
    let started = Instant::now();

    let said = went(&granted(&[LOCAL]), private.path(), url.as_str());

    assert_eq!(said.err(), Some(Refused::Cancelled));
    assert!(started.elapsed() < Duration::from_secs(5));
    taking.join().unwrap();
    heard.join().unwrap();
}

#[test]
fn the_port_a_sign_in_of_tistys_waits_at_is_never_reached() {
    let _one = one_at_a_time();
    let waiting = Loopback::open("Microsoft", false).unwrap();
    let at = format!("http://127.0.0.1:{}", waiting.port);
    let private = keeping(&[(&at, true)]);
    assert!(denied(went(&granted(&[LOCAL]), private.path(), &at)));
}

#[test]
fn a_certificate_the_person_did_not_take_is_unfit() {
    let _one = one_at_a_time();
    let certificate = base64::engine::general_purpose::STANDARD
        .decode(NAMES_ONE_ABOVE)
        .unwrap();
    let (to, met) = greeting_with(
        rustls::crypto::aws_lc_rs::default_provider(),
        rustls::DEFAULT_VERSIONS,
        certificate,
    );
    let at = format!("https://{to}");
    let private = keeping(&[(&at, true)]);

    let said = went(&granted(&[LOCAL]), private.path(), &at);

    assert_eq!(said.err(), Some(Refused::Unfit));
    assert!(!met.join().unwrap());
}

#[test]
fn a_server_that_hangs_up_is_failed_and_not_unfit() {
    let _one = one_at_a_time();
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}", door.local_addr().unwrap());
    let met = std::thread::spawn(move || drop::<(TcpStream, _)>(door.accept().unwrap()));
    let private = keeping(&[(&at, true)]);

    let said = went(&granted(&[LOCAL]), private.path(), &at);

    assert_eq!(said.err(), Some(Refused::Failed));
    met.join().unwrap();
}

#[test]
fn a_name_that_now_leads_to_another_device_at_home_is_unfit() {
    let _one = one_at_a_time();
    let (door, at) = quiet_door();
    let at = at.replace("127.0.0.1", "localhost");
    let private = held_to(&at, "192.168.77.1");

    let said = went(&granted(&[LOCAL]), private.path(), &at);

    assert_eq!(said.err(), Some(Refused::Unfit));
    assert!(door.accept().is_err());
}

#[test]
fn a_name_held_to_where_it_still_leads_is_reached() {
    let _one = one_at_a_time();
    let (url, heard) = serving(FINE.to_vec());
    let mut named = url.clone();
    named.set_host(Some("localhost")).unwrap();
    let private = held_to(&site(&named), "127.0.0.1");

    let said = went(&granted(&[LOCAL]), private.path(), named.as_str()).unwrap();

    assert_eq!(said.status, 200);
    heard.join().unwrap();
}

#[test]
fn a_public_site_that_now_leads_home_is_failed_and_says_no_more() {
    let _one = one_at_a_time();
    let (door, at) = quiet_door();
    let at = at.replace("http://127.0.0.1", "https://localhost");
    let private = keeping(&[(&at, false)]);

    let said = went(&granted(&[SITE]), private.path(), &at);

    assert_eq!(said.err(), Some(Refused::Failed));
    assert!(door.accept().is_err());
}

struct Gone(ErrorKind);

impl reqwest::dns::Resolve for Gone {
    fn resolve(&self, _: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let kind = self.0;
        Box::pin(async move {
            Err::<reqwest::dns::Addrs, Box<dyn std::error::Error + Send + Sync>>(Box::new(
                Error::new(kind, "no"),
            ))
        })
    }
}

#[test]
fn only_a_name_that_left_its_side_is_told_as_moved() {
    crate::tls::secure_connections();
    for (kind, told) in [
        (ErrorKind::PermissionDenied, true),
        (ErrorKind::NotFound, false),
    ] {
        let client = reqwest::Client::builder()
            .no_proxy()
            .dns_resolver(Arc::new(Gone(kind)))
            .build()
            .unwrap();
        let why =
            tauri::async_runtime::block_on(client.get("http://casa.test/").send()).unwrap_err();
        assert_eq!(moved(&why), told, "{why:?}");
    }
}

#[test]
fn a_secret_is_not_sent_to_a_site_the_person_gave() {
    let args = json!({
        "url": "http://127.0.0.1:8123/",
        "secret": {"setting": "token", "as": "bearer"},
    });
    let said = asked(&granted(&[LOCAL, "settings.own"]), &args);
    assert_eq!(said.err(), Some(Fault::invalid("secret")));
}

#[test]
fn a_plugin_with_only_listed_hosts_is_asked_about_no_given_site() {
    let record = holding(
        "1.0.0",
        &[("network.fetch", json!({"hosts": ["api.example.com"]}))],
    );
    assert_eq!(may(&pass(&record, "network.fetch")), None);
    let listed = asked(&record, &json!({"url": "https://api.example.com/v1"})).unwrap();
    assert_eq!(listed.given, None);
    let other = asked(&record, &json!({"url": "http://127.0.0.1:8123/"}));
    assert_eq!(other.err().map(|fault| fault.why), Some(Refused::Denied));
}

#[test]
fn a_plugin_made_for_the_first_minor_is_told_nothing_of_accounts() {
    let hosts = json!({"hosts": ["api.example.com"]});
    let record = holding("1.0.0", &[("network.fetch", hosts)]);
    let args = json!({"url": "https://api.example.com/v1", "account": "work"});
    let said = asked(&record, &args);
    assert_eq!(said.err(), Some(Fault::invalid("account")));
}

#[test]
fn a_listed_host_is_reached_as_before_even_by_a_plugin_that_may_be_given_sites() {
    let record = holding(
        "1.1.0",
        &[
            ("network.fetch", json!({"hosts": ["api.example.com"]})),
            (SITE, json!("everything")),
        ],
    );
    let listed = asked(&record, &json!({"url": "https://api.example.com/v1"})).unwrap();
    assert_eq!(listed.given, None);
    let other = asked(&record, &json!({"url": "https://other.example.com/"})).unwrap();
    assert!(other.given.is_some());
}
