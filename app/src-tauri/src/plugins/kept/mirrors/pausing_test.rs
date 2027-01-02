use serde_json::{Value, json};

use super::*;
use crate::plugins::kept::found::doc_named;
use crate::plugins::kept::mirrors::here::tests::{EVERY, Room, holding, of_docs};
use crate::plugins::running::mirrors::placed_still::{going, turned};
use tisty_plugin::record::Installed;

fn asked(said: Value) -> MirrorPause {
    serde_json::from_value(said).unwrap()
}

/// A mirror called `notes`, of one document, to the place `notes`.
fn set() -> (Room, Installed, String) {
    let mut room = Room::new();
    let record = holding(EVERY);
    let doc = room.doc("Trip");
    let union = of_docs(&room, &[&doc], "{title}.md", (true, false));
    room.keeps(&record, union);
    (room, record, doc)
}

fn says(room: &Room, record: &Installed, who: Who, said: Value) -> Result<Outcome, Refused> {
    pause(&room.session, record, &asked(said), who).map_err(|why| why.why)
}

fn stands_still(room: &Room, record: &Installed) -> bool {
    place_paused(&room.session, record, "notes").unwrap()
}

#[test]
fn a_mirror_or_one_of_its_places_stands_still_and_goes_on() {
    let (room, record, _) = set();
    for what in [
        json!({ "mirror": "notes" }),
        json!({ "place": "notes" }),
        json!({}),
    ] {
        let with = |paused: bool| {
            let mut said = what.clone();
            said["paused"] = paused.into();
            says(&room, &record, Who::Plugin, said)
        };
        assert!(!stands_still(&room, &record), "{what}");
        assert_eq!(with(true), Ok(Outcome::Done));
        assert!(stands_still(&room, &record), "{what}");
        assert_eq!(with(false), Ok(Outcome::Done));
    }
    assert!(!stands_still(&room, &record));
}

#[test]
fn one_thing_paused_is_not_all_of_its_place() {
    let (room, record, doc) = set();
    let said = json!({ "of": { "doc": doc }, "paused": true });
    assert_eq!(says(&room, &record, Who::Plugin, said), Ok(Outcome::Done));
    assert!(!stands_still(&room, &record));
    let book = Looked::of(&room.session).book().unwrap();
    let (state, _) = room.now();
    let (name, id) = (
        state.mirrors().next().unwrap().name(),
        doc_named(&state, &doc).unwrap().id.to_string(),
    );
    assert!(book.paused(&name, &id, "notes") && !book.paused(&name, "other", "notes"));
}

#[test]
fn what_the_person_paused_no_plugin_lets_go_on() {
    let (room, record, _) = set();
    let said = |paused: bool| json!({ "mirror": "notes", "paused": paused });
    assert_eq!(
        says(&room, &record, Who::Person, said(true)),
        Ok(Outcome::Done)
    );
    assert_eq!(
        says(&room, &record, Who::Plugin, said(true)),
        Ok(Outcome::Done)
    );
    assert_eq!(
        says(&room, &record, Who::Plugin, said(false)),
        Ok(Outcome::Waiting)
    );
    assert!(stands_still(&room, &record));

    assert_eq!(
        says(&room, &record, Who::Plugin, said(true)),
        Ok(Outcome::Done)
    );
    assert_eq!(
        says(&room, &record, Who::Person, said(false)),
        Ok(Outcome::Done)
    );
    assert!(
        !stands_still(&room, &record),
        "the person lets go on whatever paused it"
    );
}

#[test]
fn to_go_on_takes_back_that_pause_alone_and_no_part_of_what_is_paused_whole() {
    let (room, record, doc) = set();
    let one = |paused: bool| json!({ "of": { "doc": doc.clone() }, "paused": paused });
    let all = |paused: bool| json!({ "mirror": "notes", "paused": paused });
    let plugin = |said: Value| says(&room, &record, Who::Plugin, said);
    let person = |said: Value| says(&room, &record, Who::Person, said);
    let still = || {
        let book = Looked::of(&room.session).book().unwrap();
        let (state, _) = room.now();
        let id = doc_named(&state, &doc).unwrap().id.to_string();
        let name = state.mirrors().next().unwrap().name();
        book.paused(&name, &id, "notes")
    };
    for who in [Who::Plugin, Who::Person] {
        says(&room, &record, who, one(true)).unwrap();
        plugin(all(true)).unwrap();
        assert_eq!(plugin(json!({ "paused": false })), Ok(Outcome::Done));
        assert!(!stands_still(&room, &record));
        assert!(still(), "what was said of one thing stands");
        says(&room, &record, who, one(false)).unwrap();
        assert!(!still());
    }

    plugin(one(true)).unwrap();
    plugin(all(true)).unwrap();
    assert_eq!(plugin(one(false)), Err(Refused::Unfit));
    plugin(all(false)).unwrap();
    assert!(still(), "what was refused took nothing back");
    plugin(one(false)).unwrap();
    plugin(all(true)).unwrap();
    person(all(true)).unwrap();
    assert_eq!(plugin(one(false)), Ok(Outcome::Waiting));
    assert_eq!(plugin(all(false)), Ok(Outcome::Waiting));
    assert_eq!(person(all(false)), Ok(Outcome::Done));
    assert!(!still());
}

#[test]
fn what_is_not_there_is_missing_and_nothing_is_paused() {
    let (room, record, _) = set();
    for said in [
        json!({ "mirror": "none", "paused": true }),
        json!({ "place": "none", "paused": true }),
        json!({ "of": { "doc": "none" }, "paused": true }),
    ] {
        assert_eq!(
            says(&room, &record, Who::Plugin, said),
            Err(Refused::Missing)
        );
    }
    let folder = json!({ "of": { "place": "notes", "file": "Trip.md" }, "paused": true });
    assert_eq!(
        says(&room, &record, Who::Plugin, folder),
        Err(Refused::Invalid)
    );
    assert!(!stands_still(&room, &record));
    assert_eq!(place_paused(&room.session, &record, "none"), None);
}

#[test]
fn a_document_the_plugin_does_not_reach_is_not_there_for_it() {
    let (room, record, doc) = set();
    room.locks(&doc);
    let said = || json!({ "of": { "doc": doc.clone() }, "paused": true });
    assert_eq!(
        says(&room, &record, Who::Plugin, said()),
        Err(Refused::Missing)
    );
    assert_eq!(says(&room, &record, Who::Person, said()), Ok(Outcome::Done));
}

#[test]
fn no_plugin_pauses_what_another_one_set() {
    let (room, record, _) = set();
    let mut other = record.clone();
    other.id = "two.example".into();
    let said = json!({ "mirror": "notes", "paused": true });
    assert_eq!(
        says(&room, &other, Who::Plugin, said),
        Err(Refused::Missing)
    );
    assert_eq!(
        says(&room, &other, Who::Plugin, json!({ "paused": true })),
        Ok(Outcome::Done)
    );
    assert!(!stands_still(&room, &record));
}

#[test]
fn the_menu_of_a_place_names_it_and_turns_all_that_goes_there() {
    let (room, record, _) = set();
    assert_eq!(
        going(&room.session, &record, "notes"),
        None,
        "nobody chose where it is yet"
    );
    room.gives("notes", &room.folder("notes"), &["out"]);
    let told = |paused| {
        let one = going(&room.session, &record, "notes").unwrap();
        assert_eq!((one.title.as_str(), one.paused), ("Notes", paused));
    };
    told(false);
    turned(&room.session, &record, "notes", true).unwrap();
    told(true);
    let on = json!({ "place": "notes", "paused": false });
    assert_eq!(
        says(&room, &record, Who::Plugin, on),
        Ok(Outcome::Waiting),
        "the plugin does not take back what the person said there"
    );
    turned(&room.session, &record, "notes", false).unwrap();
    told(false);

    assert_eq!(going(&room.session, &record, "photos"), None);
    let why = |place| {
        turned(&room.session, &record, place, true)
            .unwrap_err()
            .code
    };
    assert_eq!(why("photos"), "gone");
}

#[test]
fn a_place_held_by_a_wider_pause_says_so_instead_of_seeming_to_go_on() {
    for who in [Who::Plugin, Who::Person] {
        let (room, record, _) = set();
        let wide = json!({ "mirror": "notes", "paused": true });
        says(&room, &record, who, wide).unwrap();
        let why = turned(&room.session, &record, "notes", false).unwrap_err();
        assert_eq!(why.code, "pluginPlaceHeld");
        assert!(stands_still(&room, &record));
    }
}

#[test]
fn the_person_takes_back_their_own_pause_though_the_plugin_holds_more() {
    let (room, record, _) = set();
    let wide = |paused: bool| json!({ "mirror": "notes", "paused": paused });
    says(&room, &record, Who::Plugin, wide(true)).unwrap();
    turned(&room.session, &record, "notes", true).unwrap();
    turned(&room.session, &record, "notes", false).unwrap_err();

    assert_eq!(
        says(&room, &record, Who::Plugin, wide(false)),
        Ok(Outcome::Done)
    );
    assert!(!stands_still(&room, &record), "nothing of theirs is left");
}

#[test]
fn only_the_person_lets_back_in_what_they_took_out_of_a_mirror() {
    let (room, record, doc) = set();
    let (state, _) = room.now();
    let what = Pause {
        mirror: state.mirrors().next().unwrap().name(),
        doc: Some(doc_named(&state, &doc).unwrap().id.to_string()),
        place: None,
    };
    release(&room.session, &record, std::slice::from_ref(&what)).unwrap();
    let said = || json!({ "mirror": "notes", "of": { "doc": doc }, "paused": false });
    let told = says(&room, &record, Who::Plugin, said());
    assert_eq!(told, Ok(Outcome::Waiting));
    let all = json!({ "mirror": "notes", "paused": false });
    assert_eq!(says(&room, &record, Who::Person, all), Ok(Outcome::Done));
    let out = || room.now().0.released().out.contains(&what);
    assert!(out(), "the mirror going on does not bring it back");

    assert_eq!(says(&room, &record, Who::Person, said()), Ok(Outcome::Done));
    let book = Looked::of(&room.session).book().unwrap();
    assert!(!out() && !book.stands_still(&what));
}
