use serde_json::json;
use tisty_plugin::record::Installed;

use super::super::tests::asked;
use super::*;
use crate::plugins::door::lacks;
use crate::plugins::kept::accounts::Keys;
use crate::plugins::kept::trade::tests::{ACCESS, REFRESH, good, never, nowhere, plain, saying};

const ID: &str = "weather-board";
const API: &str = "https://api.example.com/v1";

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
    let host = Refused::Lacks(Lacks::host());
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
