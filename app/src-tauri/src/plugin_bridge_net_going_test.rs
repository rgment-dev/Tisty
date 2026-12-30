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
        #[cfg(tisty_flag = "plugin_api_next")]
        content: None,
        #[cfg(tisty_flag = "plugin_api_next")]
        next: None,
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
    assert_eq!(next.body, Some(Load::text("hola")));
    assert!(next.headers.contains_key("content-type"));
    assert!(!next.headers.contains_key(AUTHORIZATION));

    let mut put = post();
    put.verb = reqwest::Method::PUT;
    let next = sent_on(&put, 302, "/v2").unwrap();
    assert_eq!(next.verb, reqwest::Method::PUT);
    assert_eq!(next.body, Some(Load::text("hola")));
}

#[cfg(tisty_flag = "plugin_api_next")]
mod to_a_site_the_person_gave {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::Arc;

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

    /// A site at home whose first page sends to its second, and what it heard.
    struct Site {
        at: String,
        paths: Paths,
        heard: Arc<Mutex<Vec<String>>>,
        _room: tempfile::TempDir,
    }

    fn sending_on() -> Site {
        crate::tls::secure_connections();
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", door.local_addr().unwrap());
        let heard = Arc::<Mutex<Vec<String>>>::default();
        let hears = Arc::clone(&heard);
        std::thread::spawn(move || {
            for line in door.incoming() {
                let mut line = line.unwrap();
                let mut said = String::new();
                BufReader::new(&line).read_line(&mut said).unwrap();
                let page = said.split(' ').nth(1).unwrap().to_owned();
                let answer: &[u8] = match page.as_str() {
                    "/a" => b"HTTP/1.1 307 Temporary Redirect\r\nLocation: /b\r\n\r\n",
                    _ => b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\nfine",
                };
                hears.lock().unwrap().push(page);
                line.write_all(answer).unwrap();
            }
        });
        let room = tempfile::tempdir().unwrap();
        let paths = Paths::new(room.path().join("data"), room.path().join("config"));
        Site {
            at,
            paths,
            heard,
            _room: room,
        }
    }

    impl Site {
        fn give(&self) {
            let folder = self.paths.private().join("addon-given-sites");
            std::fs::create_dir_all(&folder).unwrap();
            let kept = json!([{ "site": self.at, "local": true }]).to_string();
            std::fs::write(folder.join("home-board.json"), kept).unwrap();
        }

        /// What was answered, and each address the way out was asked for.
        fn asks(&self, asks: bool, yes: usize) -> (Result<u16, Refused>, Vec<String>) {
            let shown = RefCell::new(Vec::new());
            let out = |going: Going| {
                shown.borrow_mut().push(going.asked.url.path().to_owned());
                match shown.borrow().len() <= yes {
                    true => let_out(going),
                    false => allowed(Answered::Declined),
                }
            };
            let asked = asked_there(&format!("{}/a", self.at));
            let said = let_go(asked, asks, &self.paths, &out, &|| false);
            let said = said.map(|said| said.status).map_err(|fault| fault.why);
            (said, shown.into_inner())
        }

        fn heard(&self) -> Vec<String> {
            self.heard.lock().unwrap().clone()
        }
    }

    #[test]
    fn each_page_it_is_sent_on_to_waits_for_its_own_yes() {
        let site = sending_on();
        site.give();
        let (said, shown) = site.asks(true, 2);
        assert_eq!(said, Ok(200));
        assert_eq!(shown, ["/a", "/b"]);
        assert_eq!(site.heard(), ["/a", "/b"]);
    }

    #[test]
    fn a_no_to_any_of_them_is_heard_by_nobody_there_and_tells_what_did_go() {
        let site = sending_on();
        site.give();
        assert_eq!(site.asks(true, 0), (Err(NO), vec!["/a".to_owned()]));
        assert!(site.heard().is_empty());
        let (said, shown) = site.asks(true, 1);
        assert_eq!((said, shown.len()), (Ok(307), 2));
        assert_eq!(site.heard(), ["/a"]);
    }

    #[test]
    fn one_nobody_gave_is_turned_down_before_anyone_is_asked() {
        let site = sending_on();
        for asks in [true, false] {
            let (said, shown) = site.asks(asks, 2);
            assert!(said.is_err());
            assert!(shown.is_empty());
        }
        assert!(site.heard().is_empty());
    }

    #[test]
    fn when_nobody_is_asked_it_goes_on_within_the_site_by_itself() {
        let site = sending_on();
        site.give();
        let (said, shown) = site.asks(false, 1);
        assert_eq!((said, shown.len()), (Ok(200), 1));
        assert_eq!(site.heard(), ["/a", "/b"]);
    }
}

#[cfg(tisty_flag = "plugin_api_next")]
mod with_an_account {
    use std::net::TcpListener;

    use super::*;
    use crate::plugin_accounts::{self as accounts, Account, Keys};

    const ID: &str = "calendar-board";
    const SERVICE: &str = "https://accounts.example.com/authorize https://accounts.example.com/token api.example.com cdn.example.com";

    struct Kept {
        paths: Paths,
        name: String,
        key_from: TcpListener,
        _room: tempfile::TempDir,
    }

    // Ended, so any key read for it would knock at the door it is renewed at.
    fn kept() -> Kept {
        crate::tls::secure_connections();
        let key_from = TcpListener::bind("127.0.0.1:0").unwrap();
        key_from.set_nonblocking(true).unwrap();
        let at = format!("http://{}/token", key_from.local_addr().unwrap());
        let room = tempfile::tempdir().unwrap();
        let paths = Paths::new(room.path().join("data"), room.path().join("config"));
        let account = Account {
            at: Url::parse("https://accounts.example.com/authorize").unwrap(),
            client: "calendar".to_owned(),
            key_from: at.parse().unwrap(),
            sites: vec!["api.example.com".to_owned()],
        };
        let keys = Keys {
            access: "access-nobody-may-read-this-one".to_owned(),
            refresh: Some("refresh-nobody-may-read-this-one".to_owned()),
            until: Some(0),
        };
        let name = accounts::keep(&paths.private(), ID, account, &keys).unwrap();
        Kept {
            paths,
            name,
            key_from,
            _room: room,
        }
    }

    fn asked_with(url: &str, name: &str) -> Asked {
        let held = json!([
            { "id": "network.fetch", "required": false, "reach": {"hosts": ["cdn.example.com"]} },
            { "id": "network.signIn", "required": false, "reach": { "hosts": [SERVICE] } },
        ]);
        let record = json!({
            "id": ID, "name": "Calendar", "version": "1.0.0", "api": "1.1.0",
            "print": "abc", "provenance": "reviewed", "declared": held, "granted": held,
        });
        let record = Installed::read(record.to_string().as_bytes()).unwrap();
        let said = json!({ "url": url, "account": name });
        asked(&record, &said).unwrap_or_else(|_| panic!())
    }

    // As given to it now, with the door its key is renewed at.
    fn asked_of(kept: &Kept, url: &str, name: &str) -> Asked {
        let mut asked = asked_with(url, name);
        let at = format!("http://{}/token", kept.key_from.local_addr().unwrap());
        asked.account.as_mut().unwrap().given[0].key_from = at.parse().unwrap();
        asked
    }

    fn refused_unasked(kept: &Kept, url: &str, name: &str) -> Vec<Refused> {
        [true, false]
            .into_iter()
            .map(|asks| {
                let out = |_: Going| -> Result<Pass<Going>, Fault> { panic!("asked about it") };
                let asked = asked_of(kept, url, name);
                let_go(asked, asks, &kept.paths, &out, &|| false)
                    .unwrap_err()
                    .why
            })
            .collect()
    }

    #[test]
    fn a_host_they_did_not_see_is_refused_before_anyone_is_asked_or_any_key_renewed() {
        let kept = kept();
        let said = refused_unasked(&kept, "https://cdn.example.com/a", &kept.name);
        assert_eq!(said, [Refused::Unfit, Refused::Unfit]);
        assert!(kept.key_from.accept().is_err());
    }

    #[test]
    fn an_unknown_account_is_unfit_before_anyone_is_asked() {
        let kept = kept();
        let said = refused_unasked(&kept, "https://api.example.com/", "a-9");
        assert_eq!(said, [Refused::Unfit, Refused::Unfit]);
        assert!(kept.key_from.accept().is_err());
    }

    #[test]
    fn the_service_of_the_account_is_shown_and_a_no_lets_nothing_leave() {
        let kept = kept();
        let shown = RefCell::new(Vec::new());
        let out = |going: Going| {
            shown.borrow_mut().push(going.leaving().with_key);
            allowed(Answered::Declined)
        };
        let asked = asked_of(&kept, "https://api.example.com/v1", &kept.name);

        let fault = let_go(asked, true, &kept.paths, &out, &|| false).unwrap_err();

        assert_eq!(fault.why, NO);
        assert_eq!(
            shown.into_inner(),
            [Some("accounts.example.com".to_owned())]
        );
        assert!(kept.key_from.accept().is_err());
    }

    #[test]
    fn no_redirect_takes_its_key_anywhere() {
        let asked = asked_with("https://api.example.com/v1", "a-1");
        for to in [
            "/v2",
            "https://api.example.com/",
            "https://cdn.example.com/",
        ] {
            assert!(sent_on(&asked, 307, to).is_none(), "{to}");
        }
    }
}
