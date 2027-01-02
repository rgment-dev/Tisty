use std::cell::Cell;

use serde_json::{Value, json};
use tisty_plugin::accounts::SIGN_IN;
use tisty_plugin::bridge::Method;

use super::*;

const LONG: Duration = Duration::from_secs(60);

fn never() -> bool {
    false
}

fn back(said: Result<u8, Ended>, within: Duration) -> Back<u8> {
    let said = Cell::new(Some(said));
    waited(within, &never, &|_| said.take().expect("asked once"))
}

const SERVICE: &str = "https://www.example.com/authorize https://api.files.com/token api.files.com www.example.com xn--fles-vpa.com";

fn record(declared: Value, granted: Value) -> Installed {
    let grants = |lines: Value| match lines {
        Value::Null => json!([]),
        lines => json!([{ "id": SIGN_IN, "required": false, "reach": { "hosts": lines } }]),
    };
    let said = json!({
        "id": "files-board", "name": "Files", "version": "1.0.0", "api": "1.1.0", "print": "abc",
        "provenance": "reviewed", "declared": grants(declared), "granted": grants(granted),
    });
    Installed::read(said.to_string().as_bytes()).unwrap()
}

fn holding() -> Installed {
    record(json!([SERVICE]), json!([SERVICE]))
}

fn wanted(record: &Installed, at: &str) -> Result<Wanted, Fault> {
    let asked = json!({ "signInAt": at, "client": "files", "scopes": ["read"] });
    let call = Method::named("network.signIn").unwrap();
    let pass = crate::plugins::door::pass::let_in(record.clone(), call)?;
    Wanted::of(&pass, serde_json::from_value(asked).unwrap())
}

#[test]
fn the_call_only_chooses_among_what_the_person_gave() {
    let one = wanted(&holding(), "https://www.example.com/authorize").unwrap();
    assert_eq!(one.at(), "www.example.com");
    assert_eq!(one.service.key_from.as_str(), "https://api.files.com/token");
    for at in [
        "https://www.example.com/other",
        "https://www.example.com/authorize?to=me",
        "http://www.example.com/authorize",
        "https://elsewhere.com/authorize",
        "nowhere",
    ] {
        assert_eq!(
            wanted(&holding(), at).unwrap_err(),
            Fault::invalid("signInAt"),
            "{at}"
        );
    }
    let other = "https://elsewhere.com/authorize https://api.elsewhere.com/token api.elsewhere.com";
    for granted in [Value::Null, json!([other])] {
        let off = record(json!([SERVICE, other]), granted);
        let said = wanted(&off, "https://www.example.com/authorize").unwrap_err();
        assert_eq!(said.why, Refused::Denied);
    }
}

#[test]
fn a_key_or_a_site_named_in_the_call_is_turned_down() {
    for more in ["keyFrom", "sites", "hosts", "secret"] {
        let mut said =
            json!({ "signInAt": "https://www.example.com/authorize", "client": "files" });
        said[more] = json!("https://evil.example");
        assert!(
            serde_json::from_value::<NetworkSignIn>(said).is_err(),
            "{more}"
        );
    }
}

#[test]
fn every_site_the_key_goes_to_is_told_for_what_it_is() {
    let one = wanted(&holding(), "https://www.example.com/authorize").unwrap();
    let told = |published| {
        let all = sites(&one, published).into_iter();
        all.map(|one| (one.host, one.is)).collect::<Vec<_>>()
    };
    let as_told = |from| {
        vec![
            ("api.files.com".to_owned(), from),
            ("www.example.com".to_owned(), Standing::Same),
            ("xn--fles-vpa.com".to_owned(), Standing::Other),
        ]
    };
    assert_eq!(told(false), as_told(Standing::Other));
    assert_eq!(told(true), as_told(Standing::Published));
}

#[test]
fn a_name_in_other_letters_is_told_both_ways() {
    assert_eq!(
        in_its_letters("xn--fles-vpa.com").as_deref(),
        Some("fíles.com")
    );
    assert_eq!(in_its_letters("www.example.com"), None);
    assert_eq!(in_its_letters("xn--a.com"), None);
}

#[test]
fn a_yes_in_the_browser_comes_back_with_what_it_brought() {
    assert_eq!(back(Ok(7), LONG), Back::With(7));
}

#[test]
fn a_no_in_the_browser_or_a_newer_sign_in_is_declined() {
    assert_eq!(back(Err(Ended::Failed(Hitch::Lost)), LONG), Back::Declined);
    assert_eq!(back(Err(Ended::Dropped), LONG), Back::Declined);
}

#[test]
fn any_other_trouble_on_the_way_back_is_failed() {
    let broke = Err(Ended::Failed(Hitch::Broke("no".into())));
    assert_eq!(back(broke, LONG), Back::Failed);
}

#[test]
fn no_answer_in_time_is_late() {
    assert_eq!(back(Err(Ended::NoAnswer), Duration::ZERO), Back::Late);
}

#[test]
fn it_waits_on_while_there_is_time() {
    let times = Cell::new(0);
    let said = waited(LONG, &never, &|glance| {
        assert_eq!(glance, GLANCE);
        times.set(times.get() + 1);
        match times.get() {
            3 => Ok(1),
            _ => Err(Ended::NoAnswer),
        }
    });
    assert_eq!((said, times.get()), (Back::With(1), 3));
}

#[test]
fn giving_up_here_ends_the_wait() {
    let times = Cell::new(0);
    let said: Back<u8> = waited(LONG, &|| times.get() == 2, &|_| {
        times.set(times.get() + 1);
        Err(Ended::NoAnswer)
    });
    assert_eq!((said, times.get()), (Back::Left, 2));
}

fn sheet() -> Sheet {
    Sheet {
        ticket: "one".to_owned(),
        print: "abc".to_owned(),
        window: "main".to_owned(),
        wanted: wanted(&holding(), "https://www.example.com/authorize").unwrap(),
        left: Arc::default(),
    }
}

#[test]
fn what_stopped_here_is_a_no_only_when_the_person_gave_it_up() {
    let one = sheet();
    assert_eq!(one.stopped().unwrap_err().code, "stopped");
    one.left.store(true, Ordering::SeqCst);
    assert_eq!(one.stopped().unwrap(), DECLINED);
}

#[test]
fn a_page_that_was_not_let_out_is_a_no_only_when_the_person_said_it() {
    let one = sheet();
    let code = |why| one.unsent(&why).map_err(|said| said.code);
    assert_eq!(code(Refused::Declined).unwrap(), DECLINED);
    assert_eq!(code(Refused::Cancelled).unwrap_err(), "stopped");
    let lacks = tisty_plugin::bridge::missing(&holding(), "sends.confirmed");
    assert_eq!(code(Refused::Lacks(lacks)).unwrap_err(), "stopped");
    assert_eq!(code(Refused::Busy).unwrap_err(), "accountFailed");
}
