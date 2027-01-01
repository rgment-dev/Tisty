use std::cell::RefCell;

use serde_json::json;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_plugin::record::Installed;

use super::super::tests::{asked, holding};
use super::*;
use crate::plugins::asking::letting::{NO, allowed};
use crate::plugins::asking::sends::{Answered, Door, Heard};
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::door::pass::testing::pass;
use crate::plugins::kept::who::Who;

const AT: &str = "https://api.example.com/v1?q=hola";

#[cfg(tisty_flag = "plugin_api_next")]
fn more(record: &Installed, args: &Value, after: &str, paths: &Paths) -> Result<Fetched, Fault> {
    super::more(&pass(record, "network.fetch"), args, after, paths)
}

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
        #[cfg(tisty_flag = "plugin_api_next")]
        veiled: 0,
    }
}

// The only thing that makes a yes is the door, so the tests go through it too: here nobody is asked.
fn let_out(going: Going) -> Result<Yes<Going>, Fault> {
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
            package: Package::of(&holding(&["api.example.com"])),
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
    let send = |yes: Yes<Going>| {
        let asked = yes.spent().asked;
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
    let send = |_: Yes<Going>| panic!("it went out");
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
    let send = |yes: Yes<Going>| {
        let asked = yes.spent().asked;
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
    let send = |yes: Yes<Going>| {
        *times.borrow_mut() += 1;
        let next = sent_on(&yes.spent().asked, 307, "/again");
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
        package: Package::of(&holding(&["api.example.com"])),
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
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use base64::Engine;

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

    type Met = Arc<Mutex<Vec<Vec<u8>>>>;

    /// A site at home that answers each request as told by how many came before, and hangs up where told nothing.
    fn answering(reply: impl Fn(usize) -> &'static [u8] + Send + 'static) -> (Site, Met) {
        crate::tls::secure_connections();
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", door.local_addr().unwrap());
        let met = Met::default();
        let meets = Arc::clone(&met);
        std::thread::spawn(move || {
            for (before, line) in door.incoming().enumerate() {
                let mut line = line.unwrap();
                let mut reading = BufReader::new(line.try_clone().unwrap());
                let mut length = 0;
                loop {
                    let mut one = String::new();
                    reading.read_line(&mut one).unwrap();
                    if let Some(size) = one.to_lowercase().strip_prefix("content-length:") {
                        length = size.trim().parse().unwrap();
                    }
                    if one == "\r\n" || one.is_empty() {
                        break;
                    }
                }
                let mut body = vec![0; length];
                reading.read_exact(&mut body).unwrap();
                meets.lock().unwrap().push(body);
                let _ = line.write_all(reply(before));
            }
        });
        let room = tempfile::tempdir().unwrap();
        let paths = Paths::new(room.path().join("data"), room.path().join("config"));
        let site = Site {
            at,
            paths,
            heard: Arc::default(),
            _room: room,
        };
        site.give();
        (site, met)
    }

    const FINE: &[u8] = b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nfine";
    const HANGS_UP: &[u8] = b"";
    const HALF: &[u8] = b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\nabc";
    const BROKEN: &[u8] =
        b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";

    fn gone(
        site: &Site,
        verb: reqwest::Method,
        patience: Duration,
        asks: bool,
        stopped: &dyn Fn() -> bool,
    ) -> Result<u16, Refused> {
        let mut asked = asked_there(&format!("{}/a", site.at));
        asked.verb = verb;
        asked.patience = patience;
        let said = let_go(asked, asks, &site.paths, &let_out, stopped);
        said.map(|said| said.status).map_err(|fault| fault.why)
    }

    fn read_of(site: &Site, verb: reqwest::Method) -> Result<u16, Refused> {
        gone(site, verb, PATIENCE, false, &|| false)
    }

    fn times(met: &Met) -> usize {
        met.lock().unwrap().len()
    }

    #[test]
    fn a_reading_that_gets_no_answer_twice_is_answered_the_third_time() {
        for verb in [reqwest::Method::GET, reqwest::Method::HEAD] {
            let (site, met) = answering(|before| match before {
                0 | 1 => HANGS_UP,
                _ => FINE,
            });
            let started = Instant::now();
            assert_eq!(read_of(&site, verb.clone()), Ok(200), "{verb}");
            assert_eq!(times(&met), 3, "{verb}");
            assert!(started.elapsed() >= Duration::from_millis(1250), "{verb}");
        }
    }

    #[test]
    fn a_reading_that_never_gets_an_answer_goes_three_times_and_fails() {
        for reply in [HANGS_UP, HALF] {
            let (site, met) = answering(move |_| reply);
            assert_eq!(read_of(&site, reqwest::Method::GET), Err(Refused::Failed));
            assert_eq!(times(&met), 3);
        }
    }

    #[test]
    fn what_is_no_reading_goes_once() {
        for verb in [
            reqwest::Method::POST,
            reqwest::Method::PUT,
            reqwest::Method::PATCH,
            reqwest::Method::DELETE,
        ] {
            let (site, met) = answering(|_| HANGS_UP);
            assert_eq!(read_of(&site, verb.clone()), Err(Refused::Failed), "{verb}");
            assert_eq!(times(&met), 1, "{verb}");
        }
    }

    #[test]
    fn an_answer_that_says_something_went_wrong_is_an_answer() {
        let (site, met) = answering(|_| BROKEN);
        assert_eq!(read_of(&site, reqwest::Method::GET), Ok(500));
        assert_eq!(times(&met), 1);
    }

    #[test]
    fn what_the_person_was_asked_about_goes_once_for_their_one_yes() {
        let (site, met) = answering(|_| HANGS_UP);
        let said = gone(&site, reqwest::Method::GET, PATIENCE, true, &|| false);
        assert_eq!(said, Err(Refused::Failed));
        assert_eq!(times(&met), 1);
    }

    #[test]
    fn it_goes_again_only_within_the_patience_of_the_whole_call() {
        for (patience, most) in [(200, 1), (1100, 2)] {
            let (site, met) = answering(|_| HANGS_UP);
            let patience = Duration::from_millis(patience);
            let said = gone(&site, reqwest::Method::GET, patience, false, &|| false);
            assert_eq!(said, Err(Refused::Failed));
            assert_eq!(times(&met), most, "{patience:?}");
        }
    }

    #[test]
    fn stopped_while_it_rests_it_goes_no_more() {
        let (site, met) = answering(|_| HANGS_UP);
        let since = std::cell::Cell::new(None::<Instant>);
        let stopped = || {
            if times(&met) == 0 {
                return false;
            }
            let from = since.get().unwrap_or_else(Instant::now);
            since.set(Some(from));
            from.elapsed() > Duration::from_millis(60)
        };
        let said = gone(&site, reqwest::Method::GET, PATIENCE, false, &stopped);
        assert_eq!(said, Err(Refused::Cancelled));
        std::thread::sleep(Duration::from_millis(1500));
        assert_eq!(times(&met), 1);
    }

    #[test]
    fn one_that_says_it_waits_long_is_waited_for_past_eight_seconds() {
        let (site, met) = answering(|_| {
            std::thread::sleep(Duration::from_millis(8_500));
            FINE
        });
        let patience = Duration::from_secs(60);
        let said = gone(&site, reqwest::Method::GET, patience, false, &|| false);
        assert_eq!(said, Ok(200));
        assert_eq!(times(&met), 1);
    }

    fn home_record() -> Installed {
        let held = json!([
            { "id": "network.local", "required": false, "reach": "everything" },
        ]);
        let record = json!({
            "id": "home-board", "name": "Home", "version": "1.0.0", "api": "1.1.0",
            "print": "abc", "provenance": "reviewed", "declared": held, "granted": held,
        });
        Installed::read(record.to_string().as_bytes()).unwrap()
    }

    #[test]
    fn what_the_person_sees_of_the_bytes_is_the_very_bytes_that_arrive() {
        let raw = [0_u8, 255, 13, 10, 128, 0];
        let (site, met) = answering(|_| FINE);
        let args = json!({
            "url": format!("{}/a", site.at),
            "method": "POST",
            "bytes": base64::engine::general_purpose::STANDARD.encode(raw),
        });
        let asked = asked(&home_record(), &args).unwrap_or_else(|_| panic!());
        let shown = RefCell::new(Vec::new());
        let out = |going: Going| {
            shown.borrow_mut().extend(going.leaving().items);
            let_out(going)
        };

        let said = let_go(asked, true, &site.paths, &out, &|| false);

        assert_eq!(said.map(|one| one.status).ok(), Some(200));
        let shown = shown.into_inner();
        let [item] = &shown[..] else {
            panic!("{shown:?}");
        };
        assert_eq!(item.what, What::File);
        assert_eq!(&*item.bytes, &raw);
        assert_eq!(*met.lock().unwrap(), [raw.to_vec()]);
    }

    #[test]
    fn a_kept_part_is_given_only_while_the_site_is_still_given() {
        let (site, met) = answering(|_| HANGS_UP);
        let at = format!("{}/long", site.at);
        let asked = asked(&home_record(), &json!({ "url": at })).unwrap_or_else(|_| panic!());
        let text = "a".repeat(5_000_001);
        let long = Fetched {
            content: Some(tisty_plugin::calls::files::FileContent::Text { text }),
            ..said(200)
        };
        let next = parts::first(whose(&asked), long).next.unwrap();
        let args = json!({ "url": at, "after": next });
        let more = || more(&home_record(), &args, &next, &site.paths);

        crate::plugins::kept::given_sites::forget(&site.paths.private(), "home-board").unwrap();
        assert_eq!(more().unwrap_err().why, Refused::Denied);
        site.give();
        assert!(more().unwrap().next.is_none());
        assert_eq!(more().unwrap_err().why, Refused::Missing);
        assert_eq!(times(&met), 0);
    }
}

#[cfg(tisty_flag = "plugin_api_next")]
mod asking_for_what_follows {
    use super::*;

    const AT: &str = "https://api.example.com/v1";

    #[test]
    fn after_goes_beside_the_address_and_the_account_and_nothing_else() {
        assert_eq!(after(&json!({"url": AT})), Ok(None));
        assert_eq!(after(&json!({"url": AT, "method": "POST"})), Ok(None));
        for args in [
            json!({"url": AT, "after": "a.1"}),
            json!({"url": AT, "after": "a.1", "account": "a-1"}),
            json!({"url": AT, "after": "a.1", "secret": {"as": "bearer", "setting": "token"}}),
        ] {
            assert_eq!(after(&args), Ok(Some("a.1".to_owned())), "{args}");
        }
        for (name, value) in [
            ("method", json!("GET")),
            ("headers", json!({})),
            ("body", json!("x")),
            ("bytes", json!("aG9sYQ==")),
            ("form", json!("text")),
            ("waitSeconds", json!(5)),
        ] {
            let mut args = json!({"url": AT, "after": "a.1"});
            args[name] = value;
            assert_eq!(after(&args), Err(Fault::invalid("after")), "{name}");
        }
        let long = json!({"url": AT, "after": "a".repeat(65)});
        assert_eq!(after(&long), Err(Fault::invalid("after")));
    }
}

#[cfg(tisty_flag = "plugin_api_next")]
mod with_an_account {
    use std::net::TcpListener;

    use super::*;
    use crate::plugins::kept::accounts::{self as accounts, Account, Keys};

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
                let out = |_: Going| -> Result<Yes<Going>, Fault> { panic!("asked about it") };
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
    fn a_kept_part_is_given_only_while_the_account_still_is() {
        let kept = kept();
        let url = "https://api.example.com/long";
        let text = "a".repeat(5_000_001);
        let long = Fetched {
            content: Some(tisty_plugin::calls::files::FileContent::Text { text }),
            ..said(200)
        };
        let held = json!([
            { "id": "network.signIn", "required": false, "reach": { "hosts": [SERVICE] } },
        ]);
        let record = json!({
            "id": ID, "name": "Calendar", "version": "1.0.0", "api": "1.1.0",
            "print": "abc", "provenance": "reviewed", "declared": held, "granted": held,
        });
        let record = Installed::read(record.to_string().as_bytes()).unwrap();
        let first = asked(&record, &json!({ "url": url, "account": kept.name }))
            .unwrap_or_else(|_| panic!());
        let next = parts::first(whose(&first), long).next.unwrap();
        let other = Account {
            at: Url::parse("https://accounts.example.com/authorize").unwrap(),
            client: "calendar".to_owned(),
            key_from: "https://accounts.example.com/token".parse().unwrap(),
            sites: vec!["api.example.com".to_owned()],
        };
        let keys = Keys {
            access: "another-access".to_owned(),
            refresh: None,
            until: None,
        };
        let other = accounts::keep(&kept.paths.private(), ID, other, &keys).unwrap();
        let args = json!({ "url": url, "account": other, "after": next });
        let said = more(&record, &args, &next, &kept.paths);
        assert_eq!(said.unwrap_err().why, Refused::Missing);

        let args = json!({ "url": url, "account": kept.name, "after": next });
        let more = || more(&record, &args, &next, &kept.paths);

        accounts::forget(&kept.paths.private(), ID).unwrap();
        assert_eq!(more().unwrap_err().why, Refused::Unfit);
        assert!(kept.key_from.accept().is_err());
    }

    // An address nothing answers at, so the request is still under way when the account goes.
    #[test]
    fn an_account_taken_back_while_it_waits_ends_the_call() {
        let kept = kept();
        let private = kept.paths.private();
        let account = Account {
            at: Url::parse("https://accounts.example.com/authorize").unwrap(),
            client: "calendar".to_owned(),
            key_from: "https://accounts.example.com/token".parse().unwrap(),
            sites: vec!["192.0.2.1".to_owned()],
        };
        let keys = Keys {
            access: "access-of-the-silent-one".to_owned(),
            refresh: None,
            until: None,
        };
        let name = accounts::keep(&private, ID, account, &keys).unwrap();
        let mut asked = asked_with("https://api.example.com/v1", &name);
        asked.url = Url::parse("https://192.0.2.1/").unwrap();
        asked.account.as_mut().unwrap().given[0].hosts = vec!["192.0.2.1".to_owned()];
        asked.patience = std::time::Duration::from_secs(30);
        let key = Key {
            header: AUTHORIZATION,
            value: HeaderValue::from_static("Bearer access-of-the-silent-one"),
            host: "192.0.2.1".to_owned(),
            hidden: Hidden::of(&How::Bearer, "access-of-the-silent-one"),
        };
        let folder = private.clone();
        let taking = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(500));
            accounts::let_go(&folder, ID, &name).unwrap();
        });

        let said = reached(asked, Some(key), &kept.paths, true, &|| false);

        assert_eq!(said.err(), Some(Refused::Cancelled));
        taking.join().unwrap();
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

#[cfg(tisty_flag = "plugin_api_next")]
mod with_a_secret {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use tisty_plugin::calls::files::FileContent;
    use tisty_plugin::record::Grant;

    use super::super::super::tests::dripping;
    use super::*;
    use crate::plugins::kept::secrets;

    const ID: &str = "weather-board";
    const SAVED: &str = "the-value-saved-for-it-now";
    const HANDED: &str = "Bearer the-value-read-before";

    fn room(host: &str) -> (Paths, tempfile::TempDir) {
        let room = tempfile::tempdir().unwrap();
        let paths = Paths::new(room.path().join("data"), room.path().join("config"));
        secrets::keep(&paths.private(), ID, "token", host, SAVED).unwrap();
        (paths, room)
    }

    fn sending(url: Url) -> (Asked, Key) {
        crate::tls::secure_connections();
        let mut asked = post();
        asked.verb = reqwest::Method::GET;
        asked.body = None;
        asked.url = url;
        asked.headers.clear();
        asked.secret = Some(Sends {
            package: Package::of(&holding(&["api.example.com"])),
            setting: "token".to_owned(),
            header: AUTHORIZATION,
            how: How::Bearer,
        });
        let key = Key {
            header: AUTHORIZATION,
            value: HeaderValue::from_static(HANDED),
            host: "127.0.0.1".to_owned(),
            hidden: Hidden::of(&How::Bearer, "the-value-read-before"),
        };
        (asked, key)
    }

    /// Hangs up on every request, and tells what each one said.
    fn silent(then: impl Fn() + Send + 'static) -> (Url, Arc<Mutex<Vec<String>>>) {
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}/", door.local_addr().unwrap());
        let heard = Arc::<Mutex<Vec<String>>>::default();
        let hears = Arc::clone(&heard);
        std::thread::spawn(move || {
            for line in door.incoming() {
                let mut line = line.unwrap();
                let mut reading = BufReader::new(line.try_clone().unwrap());
                let mut said = String::new();
                while !said.ends_with("\r\n\r\n") {
                    if reading.read_line(&mut said).unwrap() == 0 {
                        break;
                    }
                }
                hears.lock().unwrap().push(said.to_lowercase());
                then();
                let _ = line.flush();
            }
        });
        (Url::parse(&at).unwrap(), heard)
    }

    #[test]
    fn a_reading_goes_again_with_the_key_it_had_without_reading_it_anew() {
        let (paths, _room) = room("127.0.0.1");
        let (url, heard) = silent(|| ());
        let (asked, key) = sending(url);

        let said = at_last(asked, Some(key), &paths, &|| false);

        assert_eq!(said.err().map(|fault| fault.why), Some(Refused::Failed));
        let heard = heard.lock().unwrap();
        assert_eq!(heard.len(), 3);
        let with = format!("authorization: {}", HANDED.to_lowercase());
        assert!(heard.iter().all(|one| one.contains(&with)), "{heard:?}");
    }

    #[test]
    fn a_secret_taken_back_between_two_tries_sends_it_no_more() {
        let (paths, _room) = room("127.0.0.1");
        let private = paths.private();
        let (url, heard) = silent(move || secrets::let_go(&private, ID, "token").unwrap());
        let (asked, key) = sending(url);

        let said = at_last(asked, Some(key), &paths, &|| false);

        let why = said.err().map(|fault| fault.why);
        assert!(
            matches!(why, Some(Refused::Unfit | Refused::Cancelled)),
            "{why:?}"
        );
        assert_eq!(heard.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_secret_taken_back_while_its_answer_comes_ends_the_call() {
        let (paths, _room) = room("127.0.0.1");
        let private = paths.private();
        let (url, heard) = dripping();
        let (mut asked, key) = sending(url);
        asked.patience = Duration::from_secs(30);
        let taking = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(500));
            secrets::let_go(&private, ID, "token").unwrap();
        });
        let started = Instant::now();

        let said = reached(asked, Some(key), &paths, true, &|| false);

        assert_eq!(said.err(), Some(Refused::Cancelled));
        assert!(started.elapsed() < Duration::from_secs(10));
        taking.join().unwrap();
        heard.join().unwrap();
    }

    #[test]
    fn a_kept_part_is_given_only_with_the_secret_it_was_asked_with_and_while_it_is_saved() {
        let (paths, _room) = room("api.example.com");
        let private = paths.private();
        secrets::keep(&private, ID, "other", "api.example.com", SAVED).unwrap();
        let mut record = holding(&["api.example.com"]);
        record.api = "1.1.0".to_owned();
        record.granted.push(Grant {
            id: "settings.own".to_owned(),
            required: false,
            reach: tisty_plugin::manifest::Reach::Everything,
            within: None,
        });
        let url = "https://api.example.com/secret-long";
        let secret = |setting: &str| json!({ "as": "bearer", "setting": setting });
        let args = json!({ "url": url, "secret": secret("token") });
        let first = asked(&record, &args).unwrap_or_else(|_| panic!());
        let long = Fetched {
            content: Some(FileContent::Text {
                text: "a".repeat(5_000_001),
            }),
            ..said(200)
        };
        let next = parts::first(whose(&first), long).next.unwrap();
        let with = |secret: Value| {
            let mut args = json!({ "url": url, "after": next });
            if !secret.is_null() {
                args["secret"] = secret;
            }
            more(&record, &args, &next, &paths)
        };

        for other in [secret("other"), Value::Null] {
            let why = with(other.clone()).unwrap_err().why;
            assert_eq!(why, Refused::Missing, "{other}");
        }
        secrets::let_go(&private, ID, "token").unwrap();
        assert_eq!(with(secret("token")).unwrap_err().why, Refused::Unfit);
        secrets::keep(&private, ID, "token", "api.example.com", SAVED).unwrap();
        assert!(with(secret("token")).unwrap().next.is_none());
    }
}
