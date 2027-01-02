use serde_json::Value;

use super::*;
use crate::plugins::kept::mirrors::here::tests::{EVERY, Room, holding, of_docs, to};

/// A mirror called `notes`, of one document both ways, to a folder given for them.
fn set() -> (Room, Installed, String) {
    let mut room = Room::new();
    let record = holding(EVERY);
    let doc = room.doc("Trip");
    let at = room.folder("notes");
    room.gives("notes", &at, &["out", "in"]);
    let union = of_docs(&room, &[&doc], "{title}.md", (true, true));
    room.keeps(&record, union);
    (room, record, doc)
}

fn shows(room: &Room, record: &Installed) -> KeptMirror {
    let looked = Looked::of(&room.session);
    let given = crate::plugins::kept::placed::read(&looked.paths.private(), &record.id).unwrap();
    let mut book = room.book.clone();
    // What is paused is written on the disk, and what is agreed is held by the room.
    let paused = looked.book().unwrap();
    let name = looked.state.mirrors().next().unwrap().name();
    for (one, person) in paused.pauses_of(&name) {
        match person {
            true => book.pause(one.clone(), true),
            false => book.pause_aside(one.clone(), true),
        }
    }
    let mut all = room.asks(record, |ground| {
        kept(&looked, ground, record, &given, &book)
    });
    assert_eq!(all.len(), 1, "{all:?}");
    all.remove(0)
}

fn word(room: &Room, key: &str) -> String {
    says(Looked::of(&room.session).lang, key)
}

fn part(doc: Option<&str>, place: Option<&str>) -> Part {
    Part {
        mirror: "notes".into(),
        doc: doc.map(str::to_owned),
        place: place.map(str::to_owned),
    }
}

fn plugin_pauses(room: &Room, record: &Installed, said: Value) {
    let asked: MirrorPause = serde_json::from_value(said).unwrap();
    pausing::pause(&room.session, record, &asked, Who::Plugin).unwrap();
}

#[test]
fn each_is_told_with_its_folder_its_documents_and_how_it_stands() {
    let (mut room, record, _) = set();
    let shown = shows(&room, &record);
    let what = shown.what.as_ref().unwrap();
    assert_eq!((what.way, what.docs), (MirrorWay::Both, Some(1)));
    assert_eq!(what.of.titles, [Some("Trip".to_owned())]);
    let chosen = what.places[0].chosen.as_ref().unwrap();
    assert_eq!(chosen.title, "Notes");
    assert!(chosen.at.ends_with("notes"), "{chosen:?}");
    assert_eq!(shown.said, word(&room, "toWrite"));
    assert!(!shown.waits && shown.paused.is_empty() && shown.parts.is_empty());

    room.rounds(&record);
    let shown = shows(&room, &record);
    assert_eq!(shown.said, word(&room, "inStep"));
    assert_eq!((shown.like, shown.files), (1, 1));
}

#[test]
fn the_file_that_needs_the_person_is_the_one_told_and_how_many_are_like_it() {
    let (mut room, record, doc) = set();
    let second = room.doc("Diet");
    let union = of_docs(&room, &[&doc, &second], "{title}.md", (true, false));
    room.keeps(&record, union);
    room.rounds(&record);
    std::fs::write(room.folder("notes").join("Diet.md"), "mine\n").unwrap();
    let shown = shows(&room, &record);
    assert_eq!(shown.said, word(&room, "outside"));
    assert_eq!((shown.waits, shown.like, shown.files), (true, 1, 2));
}

#[test]
fn a_folder_nobody_chose_here_is_told_as_such() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let mut union = to("{title}.md");
    union["of"] = json!({ "tags": ["none"] });
    union["ways"] = json!({ "out": true, "back": false });
    room.keeps(&record, union);
    let shown = shows(&room, &record);
    let what = shown.what.unwrap();
    assert_eq!((&what.places[0].chosen, what.docs), (&None, None));
    assert_eq!(shown.said, word(&room, "unplaced"));
    assert!(shown.waits);
}

#[test]
fn the_way_it_lacks_a_permission_for_is_told_too() {
    let (room, record, _) = set();
    let at = room.folder("notes");
    room.gives("notes", &at, &["out"]);
    let shown = shows(&room, &record);
    assert!(shown.said.ends_with(&word(&room, "backOff")), "{shown:?}");
}

#[test]
fn what_the_plugin_may_not_read_is_still_told_to_the_person() {
    let mut room = Room::new();
    let blind = holding(&["mirror.out"]);
    let doc = room.doc("Trip");
    let at = room.folder("notes");
    room.gives("notes", &at, &["out"]);
    let union = of_docs(&room, &[&doc], "{title}.md", (true, false));
    room.keeps(&blind, union);
    room.rounds(&blind);
    std::fs::write(at.join("Trip.md"), "mine\n").unwrap();
    assert_eq!(shows(&room, &blind).said, word(&room, "outside"));
}

#[test]
fn all_who_paused_it_are_told_and_the_plugin_again_when_it_pauses_after() {
    let (room, record, _) = set();
    plugin_pauses(&room, &record, json!({ "mirror": "notes", "paused": true }));
    let shown = shows(&room, &record);
    assert_eq!(shown.paused, [By::Plugin]);
    assert_eq!(shown.said, word(&room, "pausedByIt"));

    says_so(&room.session, &record, part(None, None), true).unwrap();
    let shown = shows(&room, &record);
    assert_eq!(shown.paused, [By::Person], "their word is over its own");
    assert_eq!(shown.said, word(&room, "paused"));

    plugin_pauses(&room, &record, json!({ "mirror": "notes", "paused": true }));
    let shown = shows(&room, &record);
    assert_eq!(shown.paused, [By::Person, By::Plugin]);
    let both = format!("{} {}", word(&room, "paused"), word(&room, "pausedByIt"));
    assert_eq!(shown.said, both);

    says_so(&room.session, &record, part(None, None), false).unwrap();
    assert_eq!(shows(&room, &record).paused, []);
    let again = json!({ "mirror": "notes", "paused": true });
    plugin_pauses(&room, &record, again);
    let shown = shows(&room, &record);
    assert_eq!(shown.paused, [By::Plugin]);
    assert_eq!(shown.said, word(&room, "pausedByIt"));
}

#[test]
fn to_go_on_takes_back_what_the_plugin_paused_of_it_and_not_what_the_person_did_apart() {
    let (mut room, record, doc) = set();
    let second = room.doc("Diet");
    let union = of_docs(&room, &[&doc, &second], "{title}.md", (true, true));
    room.keeps(&record, union);
    let one = |doc: &str| json!({ "mirror": "notes", "of": { "doc": doc }, "paused": true });
    plugin_pauses(&room, &record, json!({ "mirror": "notes", "paused": true }));
    plugin_pauses(&room, &record, json!({ "place": "notes", "paused": true }));
    plugin_pauses(&room, &record, one(&second));
    says_so(&room.session, &record, part(Some(&doc), None), true).unwrap();
    plugin_pauses(&room, &record, one(&doc));
    let told = shows(&room, &record).parts;
    let mut by: Vec<_> = told.iter().map(|one| one.by.as_slice()).collect();
    by.sort_by_key(|one| one.len());
    let (its, both) = ([By::Plugin], [By::Person, By::Plugin]);
    assert_eq!(
        by,
        [&its[..], &its[..], &both[..]],
        "told while all of it stands still"
    );

    says_so(&room.session, &record, part(None, None), false).unwrap();
    let shown = shows(&room, &record);
    assert_eq!(shown.paused, []);
    let apart = KeptPart {
        doc: Some(KeptDoc {
            doc: doc.clone(),
            title: Some("Trip".into()),
        }),
        place: None,
        by: vec![By::Person],
    };
    assert_eq!(shown.parts, [apart]);
    assert_eq!(shown.said, word(&room, "toWrite"), "the other one goes");

    says_so(&room.session, &record, part(Some(&doc), None), false).unwrap();
    assert!(shows(&room, &record).parts.is_empty());
}

#[test]
fn a_part_the_plugin_paused_goes_on_by_itself() {
    let (room, record, _) = set();
    plugin_pauses(&room, &record, json!({ "place": "notes", "paused": true }));
    let shown = shows(&room, &record);
    let place = Some("notes".to_owned());
    assert_eq!(shown.paused, []);
    assert_eq!(
        (&shown.parts[0].place, shown.parts[0].by.as_slice()),
        (&place, [By::Plugin].as_slice())
    );
    assert_eq!(shown.said, word(&room, "pausedByIt"), "none of it goes");
    says_so(&room.session, &record, part(None, Some("notes")), false).unwrap();
    assert!(shows(&room, &record).parts.is_empty());
}

#[test]
fn how_many_documents_is_told_only_when_they_are_looked_for() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let (doc, folder) = (room.doc("Trip"), room.files(None));
    room.moves(&doc, folder);
    let at = room.folder("notes");
    room.gives("notes", &at, &["out"]);
    let mut union = to("{title}.md");
    union["of"] = json!({ "folder": folder });
    union["ways"] = json!({ "out": true, "back": false });
    room.keeps(&record, union);
    let docs = |room: &Room| shows(room, &record).what.unwrap().docs;
    assert_eq!(docs(&room), Some(1));
    room.book = Book::fresh(&tisty_core::machine::here().unwrap());
    assert_eq!(docs(&room), None, "nobody said yes to it here");
}

#[test]
fn a_part_of_a_folder_paused_too_goes_on_only_when_the_folder_does() {
    let (room, record, doc) = set();
    let both = || part(Some(&doc), Some("notes"));
    let one = json!({ "of": { "doc": doc.clone() }, "place": "notes", "paused": true });
    for who in [Who::Plugin, Who::Person] {
        plugin_pauses(&room, &record, one.clone());
        let folder = json!({ "place": "notes", "paused": true });
        let folder: MirrorPause = serde_json::from_value(folder).unwrap();
        pausing::pause(&room.session, &record, &folder, who).unwrap();
        assert_eq!(shows(&room, &record).parts.len(), 2);
        let says = |what| says_so(&room.session, &record, what, false).unwrap();
        assert!(!says(both()), "{who:?}");
        assert_eq!(shows(&room, &record).parts.len(), 1, "{who:?}");
        assert!(says(part(None, Some("notes"))), "{who:?}");
        assert!(shows(&room, &record).parts.is_empty());
    }
}

#[test]
fn one_whose_only_document_the_person_paused_apart_is_not_told_as_going() {
    let (room, record, doc) = set();
    says_so(&room.session, &record, part(Some(&doc), None), true).unwrap();
    let shown = shows(&room, &record);
    assert_eq!((shown.paused.len(), shown.waits), (0, false));
    assert_eq!(shown.said, word(&room, "paused"));
}

#[test]
fn one_that_is_not_there_any_more_is_said_to_be_gone() {
    let (room, record, _) = set();
    let gone = Part {
        mirror: "none".into(),
        doc: None,
        place: None,
    };
    let why = says_so(&room.session, &record, gone, true).unwrap_err();
    assert_eq!(why.code, "gone");
    let none = says_so(&room.session, &record, part(Some("none"), None), true);
    assert_eq!(none.unwrap_err().code, "gone");
}

#[test]
fn a_folder_that_lost_all_it_had_is_told_to_the_person_as_empty() {
    let (mut room, record, doc) = set();
    let second = room.doc("Diet");
    let union = of_docs(&room, &[&doc, &second], "{title}.md", (true, false));
    room.keeps(&record, union);
    room.rounds(&record);
    let at = room.folder("notes");
    for one in ["Trip.md", "Diet.md"] {
        std::fs::remove_file(at.join(one)).unwrap();
    }
    let shown = shows(&room, &record);
    assert_eq!(shown.said, word(&room, "emptied"));
    assert_eq!((shown.waits, shown.like, shown.files), (true, 2, 2));
}

#[test]
fn a_file_whose_document_was_taken_away_is_told_and_makes_nothing_wait() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let at = room.folder("notes");
    room.gives("notes", &at, &["out", "in"]);
    let work = room.files(None);
    let doc = room.doc("Trip");
    room.moves(&doc, work);
    let mut union = to("{title}.md");
    union["of"] = serde_json::json!({ "folder": work.to_string() });
    union["ways"] = serde_json::json!({ "out": true, "back": true });
    union["comes"] = true.into();
    room.keeps(&record, union);
    room.rounds(&record);
    let shown = shows(&room, &record);
    assert!(
        shown
            .what
            .as_ref()
            .is_some_and(|what| what.new && !what.comes)
    );
    assert_eq!((shown.let_go, shown.files), (0, 1));

    room.drops(&doc);
    let shown = shows(&room, &record);
    assert_eq!(shown.let_go, 1);
    assert!(at.join("Trip.md").exists());
}

#[test]
fn a_folder_that_is_gone_is_told_and_another_one_takes_a_yes_of_its_own() {
    let (mut room, record, _) = set();
    let name = room.now().0.mirrors().next().unwrap().name();
    let print = room.now().0.mirrors().next().unwrap().print();
    let mut grant = room.book.granted(&name, &print).unwrap().clone();
    grant.asking = Some(mirror::Asking::Free);
    room.book.grant(&name, Some(grant));
    let stood = |room: &Room| {
        let mut shown = shows(room, &record);
        let chosen = shown.what.take().unwrap().places.remove(0).chosen.unwrap();
        assert!(chosen.brings);
        (chosen.state, shown.said)
    };
    assert_eq!(stood(&room).0, PlaceState::Ready);
    let at = room.folder("notes");
    std::fs::rename(&at, at.with_file_name("away")).unwrap();
    assert_eq!(stood(&room).0, PlaceState::Missing);

    let other = room.folder("other");
    room.gives("notes", &other, &["out", "in"]);
    assert_eq!(stood(&room), (PlaceState::Ready, word(&room, "unagreed")));
    room.rounds(&record);
    assert_eq!(std::fs::read_dir(&other).unwrap().count(), 0);
}
