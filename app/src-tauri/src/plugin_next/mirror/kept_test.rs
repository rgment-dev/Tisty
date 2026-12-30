use serde_json::{Value, json};
use tisty_core::api::syncing::mirror::{Pause, named as mirror_of};

use super::super::here::tests::{EVERY, Room, holding, of_docs, to};
use super::*;
use crate::held;

fn stand(room: &Room, record: &Installed, files: &[&str]) -> Option<OfMirrors> {
    let (state, paths) = room.now();
    let computer = held(&room.session).config.device_id.clone();
    let here = Here {
        state: &state,
        root: &paths.docs(),
        cache: None,
        computer: &computer,
        book: &room.book,
    };
    here.stand(record, &|kept| files.contains(&kept.file.as_str()))
}

fn pause(room: &mut Room, record: &Installed, file: Option<&str>, place: Option<&str>) {
    let state = room.now().0;
    let doc = file.map(|file| {
        let kept = state.docs.values().find(|one| one.file == file);
        kept.unwrap().id.to_string()
    });
    let what = Pause {
        mirror: mirror_of(&whose(record), "notes"),
        doc,
        place: place.map(str::to_owned),
    };
    room.book.pause(what, true);
}

fn out(room: &Room, files: &[&str]) -> Value {
    of_docs(room, files, "{title}.md", (true, false))
}

#[test]
fn a_document_of_a_mirror_goes_on_until_it_is_paused() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let doc = room.doc("Trip");
    let union = out(&room, &[&doc]);
    room.keeps(&record, union);
    assert_eq!(stand(&room, &record, &[&doc]), Some(OfMirrors::Kept));

    pause(&mut room, &record, None, None);
    assert_eq!(stand(&room, &record, &[&doc]), Some(OfMirrors::Paused));
}

#[test]
fn it_stands_still_only_once_paused_in_each_of_its_places() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let doc = room.doc("Trip");
    let mut union = out(&room, &[&doc]);
    let second = json!({ "place": "copies", "at": "{title}.md" });
    union["to"].as_array_mut().unwrap().push(second);
    room.keeps(&record, union);

    pause(&mut room, &record, Some(&doc), Some("notes"));
    assert_eq!(stand(&room, &record, &[&doc]), Some(OfMirrors::Kept));

    pause(&mut room, &record, Some(&doc), Some("copies"));
    assert_eq!(stand(&room, &record, &[&doc]), Some(OfMirrors::Paused));
}

#[test]
fn one_paused_document_leaves_its_neighbour_going_and_so_the_two_together() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let (one, other) = (room.doc("Trip"), room.doc("Plan"));
    let union = out(&room, &[&one, &other]);
    room.keeps(&record, union);

    pause(&mut room, &record, Some(&one), None);
    assert_eq!(stand(&room, &record, &[&one]), Some(OfMirrors::Paused));
    assert_eq!(stand(&room, &record, &[&other]), Some(OfMirrors::Kept));
    assert_eq!(
        stand(&room, &record, &[&one, &other]),
        Some(OfMirrors::Kept)
    );
}

#[test]
fn a_document_in_no_mirror_or_put_away_has_no_standing() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let (doc, apart) = (room.doc("Trip"), room.doc("Plan"));
    assert_eq!(stand(&room, &record, &[&doc]), None);

    let union = out(&room, &[&doc]);
    room.keeps(&record, union);
    assert_eq!(stand(&room, &record, &[&apart]), None);

    room.archives(&doc, true);
    assert_eq!(stand(&room, &record, &[&doc]), None);
}

#[test]
fn a_mirror_the_person_did_not_agree_to_on_this_computer_says_nothing() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let doc = room.doc("Trip");
    let union = out(&room, &[&doc]);
    room.keeps(&record, union);
    room.book.grant(&mirror_of(&whose(&record), "notes"), None);
    assert_eq!(stand(&room, &record, &[&doc]), None);
}

#[test]
fn only_the_mirrors_of_that_plugin_count_and_only_with_a_way_granted() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let doc = room.doc("Trip");
    let union = out(&room, &[&doc]);
    room.keeps(&record, union);

    let neither = holding(&["docs.read", "store.own"]);
    assert_eq!(stand(&room, &neither, &[&doc]), None);
    let mut another = holding(EVERY);
    another.id = "two.example".to_owned();
    assert_eq!(stand(&room, &another, &[&doc]), None);
}

#[test]
fn a_place_takes_only_what_its_header_says() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let doc = room.doc("Trip");
    let mut union = to("{title}.md");
    union["of"] = out(&room, &[&doc])["of"].clone();
    union["ways"] = json!({ "out": true, "back": false });
    union["to"][0]["when"] = json!({ "state": "ready" });
    room.keeps(&record, union);
    assert_eq!(stand(&room, &record, &[&doc]), None);

    let at = tisty_core::docs::resolve(&room.now().1.docs(), &doc).unwrap();
    std::fs::write(at, "---\nstate: ready\n---\n# Trip\n").unwrap();
    assert_eq!(stand(&room, &record, &[&doc]), Some(OfMirrors::Kept));
}
