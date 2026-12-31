use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::Arc;

use serde_json::json;

use super::*;

const ID: &str = "weather-board";
const ACCESS: &str = "access-nobody-may-read-this-one";
const REFRESH: &str = "refresh-nobody-may-read-this-one";
const API: &str = "https://api.example.com/v1";

struct Server {
    at: Url,
    heard: Arc<Mutex<Vec<String>>>,
}

impl Server {
    fn url(&self, path: &str) -> Url {
        self.at.join(path).unwrap()
    }

    fn heard(&self) -> Vec<String> {
        self.heard.lock().unwrap().clone()
    }

    fn body(&self) -> String {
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

fn saying(status: u16, said: Value) -> Server {
    service(move |_| (status, said.to_string()))
}

fn plain() -> reqwest::Client {
    reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap()
}

fn never() -> bool {
    false
}

fn asked_at(at: &Server) -> Result<Keys, Keyless> {
    posted(plain(), &at.url("token"), &[("a", "b")], 100, &never)
}

fn why(status: u16, said: Value) -> Option<Keyless> {
    asked_at(&saying(status, said)).err()
}

fn good() -> Value {
    json!({"access_token": ACCESS, "token_type": "Bearer"})
}

fn kept(private: &Path, key_from: Url, until: Option<i64>) -> String {
    let account = Account {
        at: Url::parse("https://accounts.example.com/authorize").unwrap(),
        client: "weather plugin".to_owned(),
        key_from,
        sites: vec!["api.example.com".to_owned()],
    };
    let keys = Keys {
        access: ACCESS.to_owned(),
        refresh: Some(REFRESH.to_owned()),
        until,
    };
    accounts::keep(private, ID, account, &keys).unwrap()
}

const SERVICE: &str =
    "https://accounts.example.com/authorize https://accounts.example.com/token api.example.com";

fn signing() -> Installed {
    let held = json!([{ "id": SIGN_IN, "required": false, "reach": { "hosts": [SERVICE] } }]);
    let record = json!({
        "id": ID, "name": "Weather", "version": "1.0.0", "api": "1.1.0",
        "print": "abc", "provenance": "reviewed", "declared": held, "granted": held,
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}

fn request(said: Value) -> Result<Asked, Fault> {
    asked(&signing(), &said)
}

/// A request with an account, given to the plugin with those very hosts.
fn with_account(key_from: Url, name: &str, hosts: &[&str]) -> (Asked, Named) {
    let mut asked = request(json!({"url": API, "account": name})).unwrap_or_else(|_| panic!());
    let named = asked.account.as_mut().unwrap();
    named.given = vec![Service {
        sign_in_at: Url::parse("https://accounts.example.com/authorize").unwrap(),
        key_from,
        hosts: hosts.iter().map(|one| (*one).to_owned()).collect(),
    }];
    let named = named.clone();
    (asked, named)
}

const HOSTS: &[&str] = &["api.example.com"];

fn nowhere() -> Url {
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
fn an_ended_key_is_renewed_with_this_form_before_it_is_sent() {
    let second = "second-access-of-twenty-or-more";
    let at = saying(200, json!({"access_token": second, "expires_in": 3600}));
    let room = tempfile::tempdir().unwrap();
    let name = kept(room.path(), at.url("token"), Some(0));

    let (asked, named) = with_account(at.url("token"), &name, HOSTS);
    let key = keyed(room.path(), &asked, &named).unwrap();

    assert_eq!(key.value.as_bytes(), format!("Bearer {second}").as_bytes());
    assert_eq!(
        at.body(),
        format!("grant_type=refresh_token&refresh_token={REFRESH}&client_id=weather+plugin")
    );
}

#[test]
fn only_a_refusal_that_never_heals_lets_the_account_go() {
    for (status, said, told, left) in [
        (400, json!({"error": "invalid_grant"}), Refused::Unfit, 0),
        (401, json!({"error": "invalid_client"}), Refused::Unfit, 0),
        (200, json!({"error": "invalid_grant"}), Refused::Unfit, 0),
        (
            400,
            json!({"error": "temporarily_unavailable"}),
            Refused::Failed,
            1,
        ),
        (403, json!("a page on the way"), Refused::Failed, 1),
        (200, json!("a page on the way"), Refused::Failed, 1),
        (500, json!({}), Refused::Failed, 1),
    ] {
        let at = saying(status, said.clone());
        let room = tempfile::tempdir().unwrap();
        let name = kept(room.path(), at.url("token"), Some(0));

        let (asked, named) = with_account(at.url("token"), &name, HOSTS);
        let answer = keyed(room.path(), &asked, &named);

        assert_eq!(answer.err(), Some(told), "{status} {said}");
        assert_eq!(
            accounts::all(room.path(), ID).unwrap().len(),
            left,
            "{said}"
        );
    }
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

#[test]
fn an_account_goes_beside_no_secret_and_no_authorization_of_the_plugins() {
    for said in [
        json!({"url": API, "account": "a-1", "secret": {"setting": "token", "as": "bearer"}}),
        json!({"url": API, "account": "a-1", "headers": {"authorization": "Bearer x"}}),
        json!({"url": API, "account": "a-1", "headers": {"Authorization": "x"}}),
    ] {
        assert_eq!(
            request(said.clone()).err(),
            Some(Fault::invalid("account")),
            "{said}"
        );
    }
}

#[test]
fn an_account_goes_with_no_half_of_an_answer() {
    for header in ["range", "If-Range"] {
        let said = json!({"url": API, "account": "a-1", "headers": {header: "bytes=0-9"}});
        assert_eq!(
            request(said).err(),
            Some(Fault::invalid("headers")),
            "{header}"
        );
    }
}

#[test]
fn an_account_is_used_only_with_the_permission_to_sign_in() {
    let record = Installed {
        api: "1.1.0".to_owned(),
        ..super::super::tests::holding(&["api.example.com"])
    };
    let said = asked(&record, &json!({"url": API, "account": "a-1"}));
    let lacking: Fault = lacks::of(&record, SIGN_IN).into();
    assert_eq!(lacking.why, Refused::Denied);
    assert_eq!(said.err(), Some(lacking));
}

#[test]
fn an_account_goes_over_https_on_its_own_port_with_no_user() {
    for url in [
        "http://api.example.com/",
        "https://api.example.com:8443/",
        "https://me@api.example.com/",
        "https://me:pass@api.example.com/",
    ] {
        let said = request(json!({"url": url, "account": "a-1"}));
        assert_eq!(
            said.err().map(|fault| fault.why),
            Some(Refused::Denied),
            "{url}"
        );
    }
}

/// What a request to `api.example.com` with an account kept for `HOSTS` is told, when that is what is given now.
fn given_now(change: impl FnOnce(&mut Vec<Service>)) -> Option<Refused> {
    let at = saying(200, good());
    let room = tempfile::tempdir().unwrap();
    let name = kept(room.path(), at.url("token"), Some(0));
    let (asked, mut named) = with_account(at.url("token"), &name, HOSTS);
    change(&mut named.given);
    let said = keyed(room.path(), &asked, &named).err();
    if said.is_some() {
        assert!(at.heard().is_empty(), "renewed for nothing");
        assert_eq!(accounts::all(room.path(), ID).unwrap().len(), 1);
    }
    said
}

#[test]
fn the_key_goes_only_while_what_is_given_says_the_same() {
    let host = Refused::Lacks(lacks::Lacks::host());
    let elsewhere = || Url::parse("https://accounts.example.com/other").unwrap();
    assert_eq!(given_now(|_| {}), None);
    assert_eq!(given_now(Vec::clear), Some(Refused::Unfit));
    assert_eq!(
        given_now(|all| all[0].key_from = elsewhere()),
        Some(Refused::Unfit)
    );
    assert_eq!(
        given_now(|all| all[0].sign_in_at = elsewhere()),
        Some(Refused::Unfit)
    );
    let other = |all: &mut Vec<Service>| all[0].hosts = vec!["cdn.example.com".to_owned()];
    assert_eq!(given_now(other), Some(host));
}

#[test]
fn a_host_given_since_waits_for_them_to_sign_in_again() {
    let at = saying(200, good());
    let room = tempfile::tempdir().unwrap();
    let name = kept(room.path(), at.url("token"), Some(0));
    let hosts = ["api.example.com", "new.example.com"];
    let (mut asked, named) = with_account(at.url("token"), &name, &hosts);
    asked.url = Url::parse("https://new.example.com/").unwrap();
    let said = keyed(room.path(), &asked, &named);
    assert_eq!(said.err(), Some(Refused::Unfit));
    assert!(at.heard().is_empty());
}

#[test]
fn a_host_of_no_account_is_refused_at_once() {
    let said = request(json!({"url": "https://other.example.com/", "account": "a-1"}));
    assert_eq!(said.err().map(|fault| fault.why), Some(Refused::Denied));
}

#[test]
fn an_unknown_account_or_one_of_another_plugin_is_unfit() {
    let room = tempfile::tempdir().unwrap();
    let name = kept(room.path(), nowhere(), None);
    let (asked, named) = with_account(nowhere(), "a-9", HOSTS);
    assert_eq!(
        open_to(room.path(), &asked, &named).err(),
        Some(Refused::Unfit)
    );

    let (mut theirs, named) = with_account(nowhere(), &name, HOSTS);
    assert!(open_to(room.path(), &theirs, &named).is_ok());
    theirs.plugin = "home-board".to_owned();
    let said = keyed(room.path(), &theirs, &named);
    assert_eq!(said.err(), Some(Refused::Unfit));
}

#[test]
fn the_key_goes_as_bearer_to_the_host_of_that_request_and_shows_nowhere() {
    let room = tempfile::tempdir().unwrap();
    let name = kept(room.path(), nowhere(), None);
    let (asked, named) = with_account(nowhere(), &name, HOSTS);

    let key = keyed(room.path(), &asked, &named).unwrap();

    assert_eq!(key.header, AUTHORIZATION);
    assert_eq!(key.value.as_bytes(), format!("Bearer {ACCESS}").as_bytes());
    assert_eq!(key.host, "api.example.com");
    assert!(!format!("{:?}", key.value).contains(ACCESS));
    assert!(!format!("{asked:?}").contains(ACCESS));
}

#[test]
fn what_the_host_repeats_of_the_key_is_hidden_from_the_answer_and_its_headers() {
    let room = tempfile::tempdir().unwrap();
    let name = kept(room.path(), nowhere(), None);
    let (mut asked, named) = with_account(nowhere(), &name, HOSTS);
    let key = keyed(room.path(), &asked, &named).unwrap();
    crate::tls::secure_connections();
    let reply = format!(
        "HTTP/1.1 200 OK\r\nETag: {ACCESS}\r\nLink: <{ACCESS}>\r\nContent-Length: {}\r\nConnection: close\r\n\r\nyou sent {ACCESS}",
        ACCESS.len() + 9
    );
    let (url, heard) = super::super::tests::serving(reply.into_bytes());
    asked.url = url;

    let said = until(PATIENCE, &never, sent(plain(), asked, Some(key)))
        .unwrap()
        .said;

    let heard = heard.join().unwrap().to_lowercase();
    assert!(heard.contains(&format!("\r\nauthorization: bearer {ACCESS}\r\n")));
    assert_eq!(said.headers["etag"], HIDDEN);
    assert_eq!(said.headers["link"], format!("<{HIDDEN}>"));
    let all = format!("{said:?}");
    assert!(all.contains(&format!("you sent {HIDDEN}")));
    assert!(!all.contains(ACCESS));
}

#[test]
fn a_key_with_slashes_is_hidden_however_an_answer_writes_them() {
    let key = "ab/cd/ef+gh==ij/klmnop-qrst";
    let hidden = Hidden::of(&How::Bearer, key);
    for said in [key.to_owned(), key.replace('/', "\\/")] {
        assert_eq!(hidden.out_of(format!("<{said}>")), format!("<{HIDDEN}>"));
    }
}
