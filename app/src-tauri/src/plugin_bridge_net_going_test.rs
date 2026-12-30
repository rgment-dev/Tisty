use std::cell::RefCell;

use serde_json::json;

use super::super::tests::holding;
use super::*;
use crate::plugin_letting::{NO, allowed};
use crate::plugin_sends::{Answered, Door, Heard, Who};

const AT: &str = "https://api.example.com/v1?q=hola";

fn asked_of(said: Value) -> Asked {
    asked(&holding(&["api.example.com", "cdn.example.com"]), &said).unwrap_or_else(|_| panic!())
}

fn post() -> Asked {
    asked_of(json!({
        "url": AT,
        "method": "POST",
        "headers": {"content-type": "text/plain", "x-key": "k", "authorization": "Bearer a"},
        "body": "hola",
    }))
}

fn going(asked: Asked) -> Going {
    Going {
        asked,
        from: None,
        with_key: None,
    }
}

fn said(status: u16) -> Fetched {
    Fetched {
        status,
        headers: BTreeMap::new(),
        body: cut(String::new()),
    }
}

// The only thing that makes a pass is the door, so the tests go through it too: here nobody is asked.
fn let_out(going: Going) -> Result<Pass<Going>, Fault> {
    let who = Who {
        id: "weather-board".to_owned(),
        name: "Weather".to_owned(),
        provenance: "reviewed",
    };
    let heard = Heard {
        tell: &|| (),
        stopped: &|| false,
    };
    allowed(Door::default().out(who, false, going, heard)?)
}

#[test]
fn all_that_goes_is_what_is_shown() {
    let leaving = Going {
        from: Some("other.example.com".to_owned()),
        with_key: Some("Token".to_owned()),
        ..going(post())
    }
    .leaving();

    assert_eq!(
        leaving.to,
        To::Site {
            host: "api.example.com".to_owned(),
            address: AT.to_owned(),
            verb: "POST".to_owned(),
            from: Some("other.example.com".to_owned()),
        }
    );
    assert_eq!(leaving.with_key.as_deref(), Some("Token"));
    let [headers, body] = &leaving.items[..] else {
        panic!("{:?}", leaving.items);
    };
    assert_eq!((headers.what, body.what), (What::Headers, What::Text));
    let mut lines: Vec<&str> = std::str::from_utf8(&headers.bytes)
        .unwrap()
        .lines()
        .collect();
    lines.sort_unstable();
    assert_eq!(
        lines,
        [
            "authorization: Bearer a",
            "content-type: text/plain",
            "x-key: k"
        ]
    );
    assert_eq!(&*body.bytes, b"hola");
}

#[test]
fn a_request_with_nothing_beside_its_address_is_shown_too() {
    let leaving = going(asked_of(json!({"url": AT}))).leaving();
    assert!(leaving.items.is_empty());
    assert!(matches!(leaving.to, To::Site { address, verb, .. } if address == AT && verb == "GET"));
}

#[test]
fn the_user_that_goes_with_a_key_is_shown_as_it_is_written() {
    let mut asked = post();
    let said = |how| {
        Some(Sends {
            record: Box::new(holding(&["api.example.com"])),
            setting: "token".to_owned(),
            header: AUTHORIZATION,
            how,
        })
    };
    asked.secret = said(How::Basic("what the agent said".to_owned()));
    let leaving = going(asked.clone()).leaving();
    assert_eq!(leaving.items[0].what, What::User);
    assert_eq!(&*leaving.items[0].bytes, b"what the agent said");

    let next = sent_on(&asked, 307, "/v2").unwrap();
    assert_eq!(going(next).leaving().items[0].what, What::User);

    for how in [How::Bearer, How::Whole, How::Basic(String::new())] {
        asked.secret = said(how);
        let items = going(asked.clone()).leaving().items;
        assert!(items.iter().all(|one| one.what != What::User));
    }
}

#[test]
fn each_place_it_is_sent_on_to_is_asked_about() {
    let shown = RefCell::new(Vec::new());
    let out = |going: Going| {
        let To::Site { address, from, .. } = going.leaving().to else {
            panic!();
        };
        shown.borrow_mut().push((address, from));
        let_out(going)
    };
    let send = |pass: Pass<Going>| {
        let asked = pass.spent().asked;
        let next = match asked.url.host_str() {
            Some("api.example.com") => sent_on(&asked, 307, "https://cdn.example.com/a"),
            _ => None,
        };
        Ok((said(if next.is_some() { 307 } else { 200 }), next))
    };

    let last = one_by_one(going(post()), &out, &send).unwrap_or_else(|_| panic!());

    assert_eq!(last.status, 200);
    assert_eq!(
        shown.into_inner(),
        [
            (AT.to_owned(), None),
            (
                "https://cdn.example.com/a".to_owned(),
                Some("api.example.com".to_owned())
            ),
        ]
    );
}

#[test]
fn a_no_to_the_first_sends_nothing() {
    let out = |_: Going| allowed(Answered::Declined);
    let send = |_: Pass<Going>| panic!("it went out");
    let fault = one_by_one(going(post()), &out, &send).unwrap_err();
    assert_eq!(fault.why, NO);
}

#[test]
fn a_no_to_where_it_is_sent_on_sends_nothing_there_and_tells_what_did_go() {
    let sent = RefCell::new(Vec::new());
    let out = |going: Going| match going.from.is_some() {
        true => allowed(Answered::Declined),
        false => let_out(going),
    };
    let send = |pass: Pass<Going>| {
        let asked = pass.spent().asked;
        sent.borrow_mut().push(asked.url.to_string());
        Ok((said(307), sent_on(&asked, 307, "https://cdn.example.com/a")))
    };

    let last = one_by_one(going(post()), &out, &send).unwrap_or_else(|_| panic!());

    assert_eq!(last.status, 307);
    assert_eq!(sent.into_inner(), [AT]);
}

#[test]
fn a_site_that_never_stops_sending_it_on_is_left() {
    let times = RefCell::new(0);
    let send = |pass: Pass<Going>| {
        *times.borrow_mut() += 1;
        let next = sent_on(&pass.spent().asked, 307, "/again");
        Ok((said(307), next))
    };

    let last = one_by_one(going(post()), &let_out, &send).unwrap_or_else(|_| panic!());

    assert_eq!(last.status, 307);
    assert_eq!(times.into_inner(), afar::REDIRECTS + 1);
}

#[test]
fn it_is_sent_on_only_where_it_may_go() {
    let to = |to: &str| sent_on(&post(), 307, to).map(|next| next.url.to_string());
    assert_eq!(to("/v2#top").as_deref(), Some("https://api.example.com/v2"));
    for one in [
        "https://evil.example.com/",
        "http://api.example.com/",
        "https://api.example.com:8443/",
        "https://me@api.example.com/",
        "file:///etc/hosts",
        "https://",
    ] {
        assert_eq!(to(one), None, "{one}");
    }
    for status in [200, 300, 304, 305, 400] {
        assert!(sent_on(&post(), status, "/v2").is_none(), "{status}");
    }
}

#[test]
fn one_with_a_secret_is_never_sent_on_to_another_host() {
    let mut asked = post();
    asked.secret = Some(Sends {
        record: Box::new(holding(&["api.example.com"])),
        setting: "token".to_owned(),
        header: AUTHORIZATION,
        how: How::Bearer,
    });
    assert!(sent_on(&asked, 307, "https://cdn.example.com/").is_none());
    assert!(sent_on(&asked, 307, "/v2").is_some());
}

#[test]
fn what_goes_on_is_what_a_browser_would_send() {
    let on = |status, to| sent_on(&post(), status, to).unwrap();
    for status in [301, 302, 303] {
        let next = on(status, "/v2");
        assert_eq!((next.verb, next.body), (reqwest::Method::GET, None));
        assert!(!next.headers.contains_key("content-type"));
        assert!(next.headers.contains_key("x-key"));
        assert!(next.headers.contains_key(AUTHORIZATION));
    }
    let next = on(308, "https://cdn.example.com/a");
    assert_eq!(next.verb, reqwest::Method::POST);
    assert_eq!(next.body.as_deref(), Some("hola"));
    assert!(next.headers.contains_key("content-type"));
    assert!(!next.headers.contains_key(AUTHORIZATION));

    let mut put = post();
    put.verb = reqwest::Method::PUT;
    let next = sent_on(&put, 302, "/v2").unwrap();
    assert_eq!(next.verb, reqwest::Method::PUT);
    assert_eq!(next.body.as_deref(), Some("hola"));
}

#[cfg(tisty_flag = "plugin_api_next")]
mod to_a_site_the_person_gave {
    use super::super::super::tests::serving;
    use super::*;

    fn asked_there(url: &str) -> Asked {
        let held = json!([
            { "id": "network.local", "required": false, "reach": "everything" },
        ]);
        let record = json!({
            "id": "home-board", "name": "Home", "version": "1.0.0", "api": "1.1.0",
            "print": "abc", "provenance": "reviewed", "declared": held, "granted": held,
        });
        let record = Installed::read(record.to_string().as_bytes()).unwrap();
        let asked = asked(&record, &json!({ "url": url })).unwrap_or_else(|_| panic!());
        assert!(asked.given.is_some());
        asked
    }

    #[test]
    fn it_is_sent_on_only_within_that_very_site() {
        let asked = asked_there("http://192.168.1.5:8123/a");
        let to = |to: &str| sent_on(&asked, 307, to).map(|next| next.url.to_string());
        assert_eq!(to("/b#top").as_deref(), Some("http://192.168.1.5:8123/b"));
        assert!(sent_on(&asked, 307, "/b").unwrap().given.is_some());
        for one in [
            "http://192.168.1.5/",
            "http://192.168.1.5:8124/",
            "https://192.168.1.5:8123/",
            "http://192.168.1.6:8123/",
            "http://me@192.168.1.5:8123/",
            "https://api.example.com/",
        ] {
            assert_eq!(to(one), None, "{one}");
        }
    }

    #[test]
    fn a_redirect_is_not_followed_before_the_person_is_asked_about_it() {
        crate::tls::secure_connections();
        let (url, heard) = serving(
            b"HTTP/1.1 307 Temporary Redirect\r\nLocation: /b\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                .to_vec(),
        );
        let room = tempfile::tempdir().unwrap();
        let paths = Paths::new(room.path().join("data"), room.path().join("config"));
        let folder = paths.private().join("addon-given-sites");
        std::fs::create_dir_all(&folder).unwrap();
        let site = url.origin().ascii_serialization();
        let kept = json!([{ "site": site, "local": true }]).to_string();
        std::fs::write(folder.join("home-board.json"), kept).unwrap();
        let asked = asked_there(url.as_str());

        let said = reached(asked.clone(), None, &paths, false, &|| false).unwrap();

        assert_eq!((said.said.status, said.to.as_deref()), (307, Some("/b")));
        assert!(heard.join().unwrap().starts_with("GET /v1 "));
        let next = sent_on(&asked, 307, &said.to.unwrap()).unwrap();
        assert_eq!(next.url.as_str(), format!("{site}/b"));
    }
}
