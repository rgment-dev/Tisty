use std::path::PathBuf;

use serde_json::json;

use super::*;
use crate::plugins::kept::mirrors::here::tests::{EVERY, Room, holding, of_docs};

/// A mirror called `notes`, of one document both ways to each folder, with the yes of the person on the disk.
fn set(places: &[&str]) -> (Room, Installed) {
    let mut room = Room::new();
    let record = holding(EVERY);
    let doc = room.doc("Trip");
    let all: Vec<(PathBuf, &str)> = places.iter().map(|one| (room.folder(one), *one)).collect();
    let given: Vec<(&str, &std::path::Path, &[&str])> = (all.iter())
        .map(|(at, place)| (*place, at.as_path(), &["out", "in"][..]))
        .collect();
    room.gives_all(&given);
    let mut union = of_docs(&room, &[&doc], "{title}.md", (true, true));
    union["to"] = places
        .iter()
        .map(|one| json!({ "place": one, "at": "{title}.md" }))
        .collect();
    room.keeps(&record, union);
    let looked = Looked::of(&room.session);
    let grant = room.book.clone();
    let (state, _) = room.now();
    let one = state.mirrors().next().unwrap();
    let grant = grant.granted(&one.name(), &one.print()).cloned();
    Book::change(&looked.home(), looked.machine().unwrap(), |book| {
        book.grant(&one.name(), grant);
    })
    .unwrap();
    (room, record)
}

fn now(room: &Room) -> Option<Leeway> {
    let looked = Looked::of(&room.session);
    let one = looked.state.mirrors().next().unwrap();
    let book = looked.book().unwrap();
    let grant = book.granted(&one.name(), &one.print())?;
    Some(of(one.whose, one.key, one.union.as_ref().unwrap(), grant))
}

fn on(room: &Room) -> Vec<Whom> {
    let all = now(room).unwrap().lets.into_iter();
    all.filter(|one| one.on).map(|one| one.what).collect()
}

fn union(said: serde_json::Value) -> Union {
    serde_json::from_value(said).unwrap()
}

#[test]
fn the_person_says_how_much_one_asks_and_changes_their_mind() {
    let (room, record) = set(&["notes"]);
    assert_eq!(now(&room).unwrap().asking, Some(Asking::Free));
    for one in [Asking::Each, Asking::First, Asking::Tells, Asking::Free] {
        asks(&room.session, &record, "notes", one).unwrap();
        assert_eq!(now(&room).unwrap().asking, Some(one));
    }
    let gone = asks(&room.session, &record, "other", Asking::Free).unwrap_err();
    assert_eq!(gone.code, "gone");
}

#[test]
fn whose_words_go_unasked_is_said_one_by_one() {
    let (room, record) = set(&["notes", "more"]);
    let said = |what, on| lets(&room.session, &record, "notes", (what, on)).unwrap();
    let all = now(&room).unwrap().lets;
    let all: Vec<Whom> = all.into_iter().map(|one| one.what).collect();
    assert_eq!(all, [Whom::Sheet, Whom::Plugin, Whom::Mirror]);
    assert!(on(&room).is_empty());
    said(Whom::Mirror, true);
    assert_eq!(on(&room), [Whom::Mirror]);
    said(Whom::Sheet, true);
    said(Whom::Mirror, false);
    assert_eq!(on(&room), [Whom::Sheet]);
}

#[test]
fn only_what_changes_something_is_offered() {
    let offered = |said| {
        let union = union(said);
        let what = loosened(&union);
        (Asking::offered(&union).len(), what)
    };
    let to = json!([{ "place": "notes", "at": "{title}.md" }]);
    let docs = json!({ "tags": ["work"] });
    let back = json!({ "of": docs, "to": to, "ways": { "out": false, "back": true } });
    assert_eq!(offered(back), (3, vec![]));
    let out = json!({ "of": docs, "to": to, "ways": { "out": true, "back": false } });
    assert_eq!(offered(out), (4, vec![Whom::Sheet, Whom::Plugin]));
    let own = json!({ "of": {}, "own": ["list"], "to": to, "ways": { "out": true, "back": true } });
    assert_eq!(offered(own), (4, vec![Whom::Plugin]));
}

#[test]
fn nothing_is_loosened_before_the_person_says_yes_to_it() {
    let (room, record) = set(&["notes"]);
    let looked = Looked::of(&room.session);
    let name = looked.state.mirrors().next().unwrap().name();
    Book::change(&looked.home(), looked.machine().unwrap(), |book| {
        book.grant(&name, None);
    })
    .unwrap();
    assert_eq!(now(&room), None);
    let no = lets(&room.session, &record, "notes", (Whom::Plugin, true)).unwrap_err();
    assert_eq!(no.code, "gone");
}

#[test]
fn what_was_loosened_goes_with_the_mirror_and_what_was_tightened_stays() {
    for (chosen, left) in [(Asking::Each, Some(Asking::Each)), (Asking::First, None)] {
        let (room, record) = set(&["notes"]);
        lets(&room.session, &record, "notes", (Whom::Plugin, true)).unwrap();
        asks(&room.session, &record, "notes", chosen).unwrap();
        let looked = Looked::of(&room.session);
        let name = looked.state.mirrors().next().unwrap().name();
        let mut asked = looked.state.mirrors().next().unwrap().union.unwrap();
        asked.asks = tisty_core::api::syncing::mirror::Ways {
            out: true,
            back: true,
        };
        crate::plugins::kept::mirrors::dropping::drop(&room.session, &record, "notes").unwrap();
        let book = looked.book().unwrap();
        assert_eq!(book.stricter(&name, &asked), left, "{chosen:?}");
    }
}
