use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use base64::Engine;

use super::*;
use crate::afar::tests::{NAMES_ONE_ABOVE, greeting_with};

fn ips(all: &[&str]) -> Vec<IpAddr> {
    all.iter().map(|one| one.parse().unwrap()).collect()
}

fn leading(to: &'static [&'static str]) -> Arc<Lookup> {
    Arc::new(move |_| Ok(ips(to)))
}

fn here() -> Option<Vec<IpAddr>> {
    Some(ips(&["127.0.0.1"]))
}

fn at(address: &str) -> Url {
    Url::parse(address).unwrap()
}

fn certificate() -> Vec<u8> {
    base64::engine::general_purpose::STANDARD
        .decode(NAMES_ONE_ABOVE)
        .unwrap()
}

// Shows a certificate of nobody's and cannot sign for it: no key is kept in this repository.
fn showing_its_own() -> (Url, JoinHandle<bool>) {
    let (to, met) = greeting_with(
        rustls::crypto::aws_lc_rs::default_provider(),
        rustls::DEFAULT_VERSIONS,
        certificate(),
    );
    (at(&format!("https://{to}/")), met)
}

fn answering(reply: String) -> (u16, JoinHandle<String>) {
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = door.local_addr().unwrap().port();
    let heard = std::thread::spawn(move || {
        let (mut line, _) = door.accept().unwrap();
        let mut said = [0; 2048];
        let read = line.read(&mut said).unwrap();
        line.write_all(reply.as_bytes()).unwrap();
        String::from_utf8_lossy(&said[..read]).into_owned()
    });
    (port, heard)
}

const FINE: &str = "HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nfine";

fn moved_to(to: &str) -> String {
    format!(
        "HTTP/1.1 302 Found\r\nLocation: {to}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    )
}

fn never() -> bool {
    false
}

fn leads(at_: &str, to: &'static [&'static str]) -> Option<Found> {
    Look::new(&never).leads_by(&at(at_), leading(to))
}

fn greeted_at(address: &Url, taken: Option<&str>) -> Greeted {
    let look = Look::new(&never);
    let found = look.leads(address).unwrap();
    look.greets(address, &found, taken)
}

fn nobody_came(door: &TcpListener) -> bool {
    door.set_nonblocking(true).unwrap();
    door.accept().is_err()
}

fn got(client: &reqwest::Client, address: &str) -> reqwest::Result<reqwest::Response> {
    tauri::async_runtime::block_on(client.get(address).send())
}

fn under_it(why: &reqwest::Error, kind: ErrorKind) -> bool {
    let mut under = std::error::Error::source(why);
    while let Some(one) = under {
        if one
            .downcast_ref::<Error>()
            .is_some_and(|one| one.kind() == kind)
        {
            return true;
        }
        under = one.source();
    }
    false
}

#[test]
fn this_computer_and_the_persons_network_are_at_home() {
    for one in [
        "127.0.0.1",
        "127.8.9.1",
        "::1",
        "10.0.0.1",
        "172.16.0.1",
        "172.31.255.254",
        "192.168.1.5",
        "100.64.0.1",
        "100.127.255.254",
        "fc00::1",
        "fd12:3456::1",
        "::ffff:192.168.1.5",
        "::ffff:127.0.0.1",
    ] {
        assert_eq!(side_of(&ips(&[one])), Some(Side::Home), "{one}");
    }
}

#[test]
fn an_address_given_out_to_the_world_is_out_there() {
    for one in [
        "1.1.1.1",
        "172.32.0.1",
        "100.128.0.1",
        "100.63.255.255",
        "2606:4700::1111",
        "::ffff:1.1.1.1",
    ] {
        assert_eq!(side_of(&ips(&[one])), Some(Side::World), "{one}");
    }
}

#[test]
fn what_is_neither_at_home_nor_out_there_is_on_no_side() {
    for one in [
        "169.254.1.1",
        "169.254.169.254",
        "fe80::1",
        "0.0.0.0",
        "::",
        "224.0.0.1",
        "ff02::1",
        "255.255.255.255",
        "2001:db8::1",
        "::ffff:169.254.1.1",
    ] {
        assert_eq!(side_of(&ips(&[one])), None, "{one}");
    }
    assert_eq!(side_of(&[]), None);
    assert_eq!(side_of(&ips(&["1.1.1.1", "169.254.1.1"])), None);
}

#[test]
fn one_address_at_home_is_enough_to_be_at_home() {
    assert_eq!(side_of(&ips(&["1.1.1.1", "192.168.1.5"])), Some(Side::Home));
}

#[test]
fn an_address_says_its_side_only_when_no_lookup_is_needed() {
    assert_eq!(says(&at("http://127.0.0.1:8/")), Some(Side::Home));
    assert_eq!(says(&at("http://[::1]/")), Some(Side::Home));
    assert_eq!(says(&at("http://localhost/")), Some(Side::Home));
    assert_eq!(says(&at("https://1.1.1.1/")), Some(Side::World));
    assert_eq!(says(&at("https://casa.test/")), None);
    assert_eq!(says(&at("http://169.254.1.1/")), None);
}

#[test]
fn a_name_is_judged_by_where_the_lookup_says_it_leads() {
    let found = |side, home: &[&str]| {
        Some(Found {
            side,
            addresses: ips(home),
        })
    };
    let at_ = "http://casa.test/";
    assert_eq!(
        leads(at_, &["192.168.1.5"]),
        found(Side::Home, &["192.168.1.5"])
    );
    assert_eq!(leads(at_, &["1.1.1.1"]), found(Side::World, &[]));
    assert_eq!(
        leads(at_, &["1.1.1.1", "10.0.0.1"]),
        found(Side::Home, &["10.0.0.1"])
    );
    assert_eq!(leads(at_, &["169.254.1.1"]), None);
    assert_eq!(leads(at_, &[]), None);
    let lost: Arc<Lookup> = Arc::new(|_| Err(ErrorKind::NotFound.into()));
    assert_eq!(Look::new(&never).leads_by(&at(at_), lost), None);
}

#[test]
fn only_so_many_addresses_at_home_are_kept_each_once() {
    let found = leads(
        "http://casa.test/",
        &[
            "10.0.0.6", "10.0.0.5", "10.0.0.5", "10.0.0.4", "10.0.0.3", "10.0.0.2", "10.0.0.1",
        ],
    );
    assert_eq!(
        found.unwrap().addresses,
        ips(&["10.0.0.1", "10.0.0.2", "10.0.0.3", "10.0.0.4"])
    );
}

#[test]
fn a_stopped_look_does_not_wait_for_its_lookup() {
    let slow: Arc<Lookup> = Arc::new(|_| {
        std::thread::sleep(Duration::from_secs(5));
        Ok(ips(&["127.0.0.1"]))
    });
    let started = Instant::now();
    let found = Look::new(&|| true).leads_by(&at("http://casa.test/"), slow);
    assert_eq!(found, None);
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn a_stopped_look_greets_nobody() {
    crate::tls::secure_connections();
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = at(&format!("https://{}/", door.local_addr().unwrap()));
    let found = Found {
        side: Side::Home,
        addresses: ips(&["127.0.0.1"]),
    };
    let said = Look::new(&|| true).greets(&address, &found, None);
    assert_eq!(said, Greeted::Silent);
    assert!(nobody_came(&door));
}

#[test]
fn addresses_that_never_answer_do_not_each_get_a_wait_of_their_own() {
    crate::tls::secure_connections();
    // Taken in by the system and never read, so every greeting waits for an answer.
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = at(&format!("https://{}/", door.local_addr().unwrap()));
    let found = Found {
        side: Side::Home,
        addresses: ips(&["127.0.0.1"; MOST_GREETED]),
    };
    let look = Look {
        until: Instant::now() + Duration::from_secs(1),
        stopped: &never,
    };
    let started = Instant::now();
    assert_eq!(look.greets(&address, &found, None), Greeted::Silent);
    assert!(started.elapsed() < REACHED_WITHIN * 2);
}

#[test]
fn a_certificate_nobody_vouches_for_is_told_by_its_mark() {
    crate::tls::secure_connections();
    for taken in [None, Some("00".repeat(32))] {
        let (address, met) = showing_its_own();
        let said = greeted_at(&address, taken.as_deref());
        assert_eq!(said, Greeted::Own(mark_of(&certificate())), "{taken:?}");
        assert!(!met.join().unwrap());
    }
}

#[test]
fn a_certificate_taken_by_its_mark_is_not_told_again_but_still_has_to_prove_its_key() {
    crate::tls::secure_connections();
    let (address, met) = showing_its_own();
    let said = greeted_at(&address, Some(&mark_of(&certificate())));
    assert_eq!(said, Greeted::Silent, "a signature of zeros was believed");
    assert!(!met.join().unwrap());
}

#[test]
fn a_port_nobody_listens_at_is_silent() {
    crate::tls::secure_connections();
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let address = at(&format!("https://127.0.0.1:{port}/"));
    assert_eq!(greeted_at(&address, None), Greeted::Silent);
}

#[test]
fn a_server_at_home_is_reached_by_its_name() {
    crate::tls::secure_connections();
    let (port, heard) = answering(FINE.to_owned());
    let (client, turning) =
        client_looking_up(|_| true, None, here(), leading(&["127.0.0.1"])).unwrap();
    let answer = got(&client, &format!("http://casa.test:{port}/")).unwrap();
    assert_eq!(answer.status().as_u16(), 200);
    assert!(heard.join().unwrap().contains("casa.test"));
    assert!(!turning.turned_down());
}

#[test]
fn a_name_that_now_leads_outside_is_refused() {
    crate::tls::secure_connections();
    let (client, _) = client_looking_up(|_| true, None, None, leading(&["1.1.1.1"])).unwrap();
    let why = got(&client, "http://casa.test:9/").unwrap_err();
    assert!(why.is_connect(), "{why:?}");
    assert!(under_it(&why, ErrorKind::PermissionDenied), "{why:?}");
}

#[test]
fn a_redirect_that_is_not_let_is_answered_as_it_came() {
    crate::tls::secure_connections();
    let other = TcpListener::bind("127.0.0.1:0").unwrap();
    let elsewhere = format!("http://{}/", other.local_addr().unwrap());
    let (port, heard) = answering(moved_to(&elsewhere));
    let lets = move |to: &Url| to.port() == Some(port);
    let (client, _) = client_looking_up(lets, None, here(), leading(&["127.0.0.1"])).unwrap();
    let answer = got(&client, &format!("http://casa.test:{port}/")).unwrap();
    assert_eq!(answer.status().as_u16(), 302);
    heard.join().unwrap();
    other.set_nonblocking(true).unwrap();
    assert!(other.accept().is_err());
}

#[test]
fn a_redirect_out_to_the_world_is_not_followed_though_it_is_let() {
    crate::tls::secure_connections();
    let (port, heard) = answering(moved_to("http://1.1.1.1:9/"));
    let (client, _) = client_looking_up(|_| true, None, here(), leading(&["127.0.0.1"])).unwrap();
    let answer = got(&client, &format!("http://casa.test:{port}/")).unwrap();
    assert_eq!(answer.status().as_u16(), 302);
    heard.join().unwrap();
}

#[test]
fn a_name_held_to_its_addresses_is_reached_at_no_other_one_at_home() {
    crate::tls::secure_connections();
    let (port, heard) = answering(FINE.to_owned());
    let address = format!("http://casa.test:{port}/");
    let elsewhere = Some(ips(&["192.168.77.1"]));
    let (client, _) =
        client_looking_up(|_| true, None, elsewhere, leading(&["127.0.0.1"])).unwrap();
    let why = got(&client, &address).unwrap_err();
    assert!(under_it(&why, ErrorKind::PermissionDenied), "{why:?}");
    let held = Some(ips(&["127.0.0.1"]));
    let (client, _) = client_looking_up(|_| true, None, held, leading(&["127.0.0.1"])).unwrap();
    assert_eq!(got(&client, &address).unwrap().status().as_u16(), 200);
    heard.join().unwrap();
}

#[test]
fn a_certificate_of_its_own_passes_only_by_its_exact_mark() {
    crate::tls::secure_connections();
    let exact = mark_of(&certificate());
    for (taken, turned) in [
        (None, true),
        (Some("00".repeat(32)), true),
        (Some(exact), false),
    ] {
        let (address, met) = showing_its_own();
        let (client, turning) =
            client_looking_up(|_| true, taken.as_deref(), here(), leading(&["127.0.0.1"])).unwrap();
        assert!(got(&client, address.as_str()).is_err(), "{taken:?}");
        assert_eq!(turning.turned_down(), turned, "{taken:?}");
        assert!(!met.join().unwrap());
    }
}

// Self-signed for `home.test` by the key whose seed is 32 bytes of 7, which is nobody's.
const ITS_OWN: &str = "\
    MIIBVTCCAQegAwIBAgIULqdZWBpZ4CO4jEadbKLO7gA0YfwwBQYDK2VwMBQxEjAQBgNVBAMMCWhvbWUudGVzdDAgFw0yNjEy\
    MzAwMjI0MDdaGA8yMTI2MTIwNjAyMjQwN1owFDESMBAGA1UEAwwJaG9tZS50ZXN0MCowBQYDK2VwAyEA6kpsY+KcUgq+9VB7\
    Ey7F+ZVHdq6+vnuSQh7qaRRG0iyjaTBnMB0GA1UdDgQWBBRMXs5AI6A0HuKs/8xNFxVKhU8C5TAfBgNVHSMEGDAWgBRMXs5A\
    I6A0HuKs/8xNFxVKhU8C5TAPBgNVHRMBAf8EBTADAQH/MBQGA1UdEQQNMAuCCWhvbWUudGVzdDAFBgMrZXADQQCTLwIXEwqh\
    88Zz2A9bEFWEajH3HIMTzLbf+54BhsvI36sqdDQygO5ceQjqZL7XKQBxBko2R/Ujh/llI2kr6MsD";

fn its_own() -> Vec<u8> {
    base64::engine::general_purpose::STANDARD
        .decode(ITS_OWN)
        .unwrap()
}

fn serving_its_own(versions: &[&'static rustls::SupportedProtocolVersion]) -> u16 {
    let provider = rustls::crypto::aws_lc_rs::default_provider();
    let mut key = b"\x30\x2e\x02\x01\x00\x30\x05\x06\x03\x2b\x65\x70\x04\x22\x04\x20".to_vec();
    key.extend([7; 32]);
    let key = rustls::pki_types::PrivateKeyDer::Pkcs8(key.into());
    let config = rustls::ServerConfig::builder_with_provider(Arc::new(provider))
        .with_protocol_versions(versions)
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![its_own().into()], key)
        .unwrap();
    let config = Arc::new(config);
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = door.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for line in door.incoming() {
            let mut session = rustls::ServerConnection::new(Arc::clone(&config)).unwrap();
            let mut line = line.unwrap();
            let mut speaking = rustls::Stream::new(&mut session, &mut line);
            if speaking.read(&mut [0; 2048]).is_ok_and(|read| read > 0) {
                let _ = speaking.write_all(FINE.as_bytes());
            }
        }
    });
    port
}

#[test]
fn a_server_at_home_with_a_certificate_of_its_own_answers_once_it_is_taken() {
    crate::tls::secure_connections();
    for version in rustls::ALL_VERSIONS {
        let port = serving_its_own(&[version]);
        let address = format!("https://home.test:{port}/");
        let asked = |taken: Option<&str>| {
            let (client, turning) =
                client_looking_up(|_| true, taken, here(), leading(&["127.0.0.1"])).unwrap();
            let said = got(&client, &address).map(|one| one.status().as_u16());
            (said.ok(), turning.turned_down())
        };
        let mark = mark_of(&its_own());
        assert_eq!(asked(Some(&mark)), (Some(200), false), "{version:?}");
        assert_eq!(asked(None), (None, true), "{version:?}");
        assert_eq!(
            asked(Some(&mark_of(b"another"))),
            (None, true),
            "{version:?}"
        );

        let here = at(&format!("https://127.0.0.1:{port}/"));
        assert_eq!(greeted_at(&here, None), Greeted::Own(mark.clone()));
        assert_eq!(greeted_at(&here, Some(&mark)), Greeted::Known);
    }
}

#[test]
fn a_name_at_home_never_comes_to_lead_to_this_computer() {
    crate::tls::secure_connections();
    let (door, port) = {
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = door.local_addr().unwrap().port();
        (door, port)
    };
    door.set_nonblocking(true).unwrap();
    for leads in [&["127.0.0.1"], &["::ffff:127.0.0.1"], &["::1"]] {
        let (client, _) = client_looking_up(|_| true, None, None, leading(leads)).unwrap();
        let why = got(&client, &format!("http://nas.local:{port}/")).unwrap_err();
        assert!(under_it(&why, ErrorKind::PermissionDenied), "{why:?}");
    }
    assert!(door.accept().is_err());
}

#[test]
fn a_name_at_home_may_move_only_from_one_device_to_another() {
    let device = "192.168.1.20".parse().unwrap();
    let this = "127.0.0.1".parse().unwrap();
    assert!(may_be_at(Some("nas.local"), device, None));
    assert!(!may_be_at(Some("nas.local"), this, None));
    assert!(may_be_at(Some("localhost"), this, None));
    assert!(may_be_at(None, this, None));
    assert!(may_be_at(Some("mybox"), this, Some(&[this])));
    assert!(!may_be_at(Some("mybox"), device, Some(&[this])));
}
