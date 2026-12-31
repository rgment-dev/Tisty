use tisty_core::Op;
use tisty_core::event::{DocAdd, Said};
use ulid::Ulid;

use super::*;
use crate::housed::Housed;
use tisty_core::Paths;

const WHO: &str = "scribe";
const ANOTHER: &str = "another";
const SHORT: &str = "# Acta\n\nuno\n";
const SHORTER: &str = "# Acta\n\nun\n";
const LONG: &str = "a much longer body with no heading at all, to weigh the most of them\n";

fn room() -> Housed<Mutex<Session>> {
    Housed::new(|at| {
        let paths = Paths::new(at.join("data"), at.join("config"));
        std::fs::create_dir_all(paths.docs()).unwrap();
        Mutex::new(Session::at(paths).unwrap())
    })
}

fn paths(session: &Mutex<Session>) -> Paths {
    held(session).paths.clone()
}

fn made(session: &Mutex<Session>, body: &str) -> (Ulid, String) {
    let mut now = held(session);
    let made = tisty_core::docs::create(&now.paths.docs(), &now.config.device_id, body).unwrap();
    let id = Ulid::generate();
    let d = DocAdd {
        file: made.id.clone(),
        order: made.id.clone(),
        said: Some(Said::of(body)),
        ..DocAdd::default()
    };
    now.commit(Op::DocAdd { id, d }).unwrap();
    (id, made.id)
}

fn kept(session: &Mutex<Session>, file: &str, by: &str, name: Option<&str>, body: &str) {
    let paths = paths(session);
    tisty_core::docs::write(&paths.docs(), file, body).unwrap();
    let ask = named::Asked {
        by,
        name,
        version: None,
        at: jiff::Timestamp::from_second(1_800_000_000).unwrap(),
        room: u64::MAX,
        blind: false,
    };
    let done = named::keep(&paths.docs(), paths.data(), file, &ask).unwrap();
    assert!(matches!(done, named::Kept::As(_)), "{done:?}");
}

fn each(session: &Mutex<Session>, file: &str, by: &str) {
    let paths = paths(session);
    named::keep_each(&paths.docs(), paths.data(), file, by, true).unwrap();
}

fn bytes(bodies: &[&str]) -> u64 {
    bodies.iter().map(|body| body.len() as u64).sum()
}

fn one(id: &str, title: Option<&str>, bodies: &[&str], named: usize, each: bool) -> OfADoc {
    OfADoc {
        id: id.to_owned(),
        title: title.map(str::to_owned),
        versions: bodies.len(),
        named,
        bytes: bytes(bodies),
        each,
    }
}

#[test]
fn nothing_kept_says_no_documents_and_the_days_by_default() {
    let session = room();

    let said = shelves(&session, WHO);

    let empty = Shelves {
        bytes: 0,
        most: named::ONE_WEIGHS_AT_MOST,
        days: 30,
        docs: Vec::new(),
    };
    assert_eq!(said, empty);
}

#[test]
fn the_shelves_say_each_document_the_heaviest_first_and_nothing_of_another() {
    let session = room();
    held(&session).config.history_days = Some(5);
    let (_, small) = made(&session, SHORT);
    kept(&session, &small, WHO, Some("signed"), SHORT);
    kept(&session, &small, WHO, None, SHORTER);
    kept(&session, &small, ANOTHER, Some("theirs"), LONG);
    let (_, big) = made(&session, "# Big\n");
    kept(&session, &big, WHO, None, LONG);
    each(&session, &big, WHO);
    let (_, heard) = made(&session, "# Heard\n");
    each(&session, &heard, WHO);
    let (_, not_mine) = made(&session, "# Theirs\n");
    kept(&session, &not_mine, ANOTHER, None, SHORT);
    each(&session, &not_mine, ANOTHER);

    let said = shelves(&session, WHO);

    assert_eq!(
        said.docs,
        [
            one(&big, Some("Big"), &[LONG], 0, true),
            one(&small, Some("Acta"), &[SHORT, SHORTER], 1, false),
            one(&heard, Some("Heard"), &[], 0, true),
        ]
    );
    assert_eq!(said.bytes, bytes(&[LONG, SHORT, SHORTER]));
    assert_eq!(said.bytes, named::weighs(paths(&session).data(), WHO));
    assert_eq!((said.most, said.days), (named::ONE_WEIGHS_AT_MOST, 5));

    let told = serde_json::to_value(&said).unwrap();
    assert_eq!(
        told["docs"][2],
        serde_json::json!({
            "id": heard, "title": "Heard", "versions": 0, "named": 0, "bytes": 0, "each": true
        })
    );
    assert_eq!(told["days"], 5);
    assert_eq!(told["most"], named::ONE_WEIGHS_AT_MOST);
    assert_eq!(told["bytes"], said.bytes);
}

#[test]
fn a_document_with_no_title_says_none() {
    let session = room();
    let (_, untitled) = made(&session, "");
    kept(&session, &untitled, WHO, None, SHORT);

    let said = shelves(&session, WHO);

    assert_eq!(said.docs, [one(&untitled, None, &[SHORT], 0, false)]);
}

#[test]
fn a_document_that_is_here_no_more_has_no_title() {
    let session = room();
    let (id, gone) = made(&session, SHORT);
    kept(&session, &gone, WHO, None, SHORT);
    held(&session).commit(Op::DocDelete { id }).unwrap();

    let said = shelves(&session, WHO);

    assert_eq!(said.docs, [one(&gone, None, &[SHORT], 0, false)]);
}

#[test]
fn letting_go_takes_one_document_or_all_of_this_plugin_alone() {
    let session = room();
    let (_, first) = made(&session, SHORT);
    let (_, second) = made(&session, SHORT);
    for file in [&first, &second] {
        kept(&session, file, WHO, Some("signed"), SHORT);
        kept(&session, file, ANOTHER, None, SHORTER);
        each(&session, file, WHO);
    }
    let theirs = shelves(&session, ANOTHER);

    let_go(&session, WHO, Some(&first)).unwrap();

    let said = shelves(&session, WHO);
    assert_eq!(
        said.docs,
        [
            one(&second, Some("Acta"), &[SHORT], 1, true),
            one(&first, Some("Acta"), &[], 0, true),
        ]
    );
    assert_eq!(shelves(&session, ANOTHER), theirs);

    let_go(&session, WHO, None).unwrap();

    let said = shelves(&session, WHO);
    let mut left = [first.clone(), second.clone()];
    left.sort();
    assert_eq!(said.bytes, 0);
    assert_eq!(
        said.docs,
        left.map(|id| one(&id, Some("Acta"), &[], 0, true))
    );
    assert_eq!(shelves(&session, ANOTHER), theirs);
}

#[test]
fn only_its_own_versions_with_a_name_are_counted() {
    let session = room();
    assert_eq!(named_by(&session, WHO), 0);
    let (_, first) = made(&session, SHORT);
    let (_, second) = made(&session, SHORT);
    kept(&session, &first, WHO, Some("signed"), SHORT);
    kept(&session, &first, WHO, None, SHORTER);
    kept(&session, &first, ANOTHER, Some("theirs"), LONG);
    kept(&session, &second, WHO, Some("sent"), SHORT);

    assert_eq!(named_by(&session, WHO), 2);
    assert_eq!(named_by(&session, ANOTHER), 1);
}
