use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use serde_json::json;

use super::*;

pub const ACCESS: &str = "access-nobody-may-read-this-one";
pub const REFRESH: &str = "refresh-nobody-may-read-this-one";

pub struct Server {
    at: Url,
    heard: Arc<Mutex<Vec<String>>>,
}

impl Server {
    pub fn url(&self, path: &str) -> Url {
        self.at.join(path).unwrap()
    }

    pub fn heard(&self) -> Vec<String> {
        self.heard.lock().unwrap().clone()
    }

    pub fn body(&self) -> String {
        let heard = self.heard();
        heard[0].split_once("\r\n\r\n").unwrap().1.to_owned()
    }
}

fn service(reply: impl Fn(&str) -> (u16, String) + Send + 'static) -> Server {
    crate::tls::secure_connections();
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = Url::parse(&format!("http://{}/", door.local_addr().unwrap())).unwrap();
    let heard = Arc::<Mutex<Vec<String>>>::default();
    let hears = Arc::clone(&heard);
    std::thread::spawn(move || {
        for line in door.incoming() {
            let mut line = line.unwrap();
            let mut reading = BufReader::new(line.try_clone().unwrap());
            let (mut said, mut length) = (String::new(), 0);
            loop {
                let mut one = String::new();
                reading.read_line(&mut one).unwrap();
                if let Some(size) = one.to_lowercase().strip_prefix("content-length:") {
                    length = size.trim().parse().unwrap();
                }
                said.push_str(&one);
                if one == "\r\n" || one.is_empty() {
                    break;
                }
            }
            let mut body = vec![0; length];
            reading.read_exact(&mut body).unwrap();
            said.push_str(&String::from_utf8(body).unwrap());
            let page = said.split(' ').nth(1).unwrap().to_owned();
            let (status, answer) = reply(&page);
            hears.lock().unwrap().push(said);
            let head = format!(
                "HTTP/1.1 {status} Said\r\nContent-Length: {}\r\nConnection: close\r\nLocation: /elsewhere\r\n\r\n",
                answer.len()
            );
            let _ = line.write_all(head.as_bytes());
            let _ = line.write_all(answer.as_bytes());
        }
    });
    Server { at, heard }
}

pub fn saying(status: u16, said: Value) -> Server {
    service(move |_| (status, said.to_string()))
}

pub fn plain() -> reqwest::Client {
    reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap()
}

pub fn never() -> bool {
    false
}

fn asked_at(at: &Server) -> Result<Keys, Keyless> {
    posted(plain(), &at.url("token"), &[("a", "b")], 100, &never)
}

fn why(status: u16, said: Value) -> Option<Keyless> {
    asked_at(&saying(status, said)).err()
}

pub fn good() -> Value {
    json!({"access_token": ACCESS, "token_type": "Bearer"})
}

pub fn nowhere() -> Url {
    Url::parse("http://127.0.0.1:9/token").unwrap()
}

#[test]
fn the_code_is_traded_with_this_form_and_nothing_else() {
    let at = saying(200, good());
    let came = ("the code", "verifier~1", "http://127.0.0.1:5000/back");

    let keys = traded("weather plugin", &at.url("token"), came, &never).ok();

    assert_eq!(
        keys.map(|keys| keys.access.clone()).as_deref(),
        Some(ACCESS)
    );
    assert_eq!(
        at.body(),
        "grant_type=authorization_code&code=the+code&redirect_uri=http%3A%2F%2F127.0.0.1%3A5000%2Fback&client_id=weather+plugin&code_verifier=verifier%7E1"
    );
    let head = at.heard()[0].to_lowercase();
    assert!(head.starts_with("post /token "));
    assert!(head.contains("\r\ncontent-type: application/x-www-form-urlencoded\r\n"));
    assert!(head.contains("\r\naccept: application/json\r\n"));
    assert!(!head.contains("\r\nauthorization:"));
}

#[test]
fn how_long_a_key_lasts_is_read_as_a_number_or_as_text() {
    for (said, until) in [
        (json!(3600), Some(3700)),
        (json!("3600"), Some(3700)),
        (json!(0), Some(100)),
        (json!(i64::MAX), Some(i64::MAX)),
        (json!(-1), None),
        (json!("soon"), None),
        (Value::Null, None),
    ] {
        let at = saying(
            200,
            json!({"access_token": ACCESS, "expires_in": said, "refresh_token": REFRESH}),
        );
        let keys = asked_at(&at).ok().unwrap();
        assert_eq!(keys.until, until, "{said}");
        assert_eq!(keys.refresh.as_deref(), Some(REFRESH));
    }
    let empty = saying(200, json!({"access_token": ACCESS, "refresh_token": ""}));
    assert_eq!(asked_at(&empty).ok().unwrap().refresh, None);
}

#[test]
fn a_named_refusal_is_gone_and_any_other_trouble_is_not() {
    for error in FOR_GOOD {
        assert_eq!(why(400, json!({ "error": error })), Some(Keyless::Gone));
    }
    for status in [201, 302, 400, 401, 403, 404, 429, 500, 503] {
        assert_eq!(why(status, good()), Some(Keyless::Failed), "{status}");
    }
    assert_eq!(why(200, json!("not a key")), Some(Keyless::Unfit));
    let silent = posted(plain(), &nowhere(), &[], 0, &never);
    assert_eq!(silent.err(), Some(Keyless::Failed));
}

#[test]
fn a_trade_is_not_sent_on_elsewhere() {
    let at = saying(307, good());
    let said = traded("c", &at.url("token"), ("a", "b", "c"), &never);
    assert_eq!(said.err(), Some(Keyless::Failed));
    assert_eq!(at.heard().len(), 1);
}

#[test]
fn a_stopped_trade_is_told_as_stopped() {
    let at = saying(200, good());
    let said = posted(plain(), &at.url("token"), &[], 0, &|| true);
    assert_eq!(said.err(), Some(Keyless::Stopped));
}

#[test]
fn only_a_bearer_key_is_taken() {
    for kind in ["Bearer", "bearer", "BEARER"] {
        let said = json!({"access_token": ACCESS, "token_type": kind});
        assert_eq!(why(200, said), None, "{kind}");
    }
    assert_eq!(why(200, json!({"access_token": ACCESS})), None);
    for kind in ["mac", "Basic", ""] {
        let said = json!({"access_token": ACCESS, "token_type": kind});
        assert_eq!(why(200, said), Some(Keyless::Unfit), "{kind}");
    }
}

#[test]
fn a_key_no_header_takes_is_refused() {
    for key in [
        "with a space in it, long enough",
        "with-a-line-break\r\nx-more: 1-long",
        "with-a-tab\tin-it-and-long-enough",
        "not-plain-ascii-ñ-and-long-enough",
    ] {
        let said = json!({"access_token": key});
        assert_eq!(why(200, said), Some(Keyless::Unfit), "{key:?}");
    }
}

#[test]
fn a_key_too_short_to_hide_or_past_the_limit_is_refused() {
    let of = |length: usize| why(200, json!({"access_token": "k".repeat(length)}));
    assert_eq!(SHORTEST_HIDDEN, 20);
    assert_eq!(of(0), Some(Keyless::Unfit));
    assert_eq!(of(SHORTEST_HIDDEN - 1), Some(Keyless::Unfit));
    assert_eq!(of(SHORTEST_HIDDEN), None);
    assert_eq!(of(LONGEST_KEY), None);
    assert_eq!(of(LONGEST_KEY + 1), Some(Keyless::Unfit));
}

#[test]
fn an_answer_past_the_limit_is_not_read() {
    let of = |padding: usize| {
        why(
            200,
            json!({"access_token": ACCESS, "more": "a".repeat(padding)}),
        )
    };
    assert_eq!(of(MOST_SAID - 200), None);
    assert_eq!(of(MOST_SAID), Some(Keyless::Failed));
}

fn card(of: &str, authorize: &str, token: &str) -> String {
    json!({
        "authorization_endpoint": format!("{of}{authorize}"),
        "token_endpoint": format!("{of}{token}"),
    })
    .to_string()
}

fn publishing(path: &'static str, authorize: &'static str, token: &'static str) -> bool {
    let origin = Arc::new(Mutex::new(String::new()));
    let told = Arc::clone(&origin);
    let at = service(move |page| match page == path {
        true => (200, card(&told.lock().unwrap(), authorize, token)),
        false => (404, String::new()),
    });
    *origin.lock().unwrap() = at.at.origin().ascii_serialization();
    says_so(&plain(), &at.url("authorize"), &at.url("token"), &never)
}

#[test]
fn a_service_says_so_in_either_of_the_places_it_publishes() {
    for path in PUBLISHED {
        assert!(publishing(path, "/authorize", "/token"), "{path}");
    }
    assert!(!publishing("/somewhere-else", "/authorize", "/token"));
}

#[test]
fn a_card_counts_only_when_both_addresses_are_the_very_same() {
    for (authorize, token) in [
        ("/authorize", "/other"),
        ("/other", "/token"),
        ("/authorize/", "/token"),
        ("/authorize", "/token?a=1"),
    ] {
        assert!(
            !publishing(PUBLISHED[0], authorize, token),
            "{authorize} {token}"
        );
    }
}

#[test]
fn a_look_for_the_card_that_is_stopped_or_finds_nobody_says_nothing() {
    let at = saying(200, json!({}));
    assert!(!says_so(&plain(), &at.url("a"), &at.url("b"), &|| true));
    assert!(!says_so(&plain(), &nowhere(), &nowhere(), &never));
}
