use serde_json::json;

use super::super::here::tests::{EVERY, HERE, Room, holding, to};
use super::super::in_settings::told_of;
use super::*;
use crate::plugins::kept::placed::chosen_here;

/// A mirror called `notes` that came from another computer: nobody chose its folder nor said yes to it here.
fn came() -> (Room, Installed) {
    let mut room = Room::new();
    let record = holding(EVERY);
    let mut union = to("{title}.md");
    union["of"] = json!({ "tags": ["none"] });
    union["ways"] = json!({ "out": true, "back": false });
    room.keeps(&record, union);
    (room, record)
}

fn stands(room: &Room, record: &Installed) -> (bool, bool, String) {
    let all = told_of(&room.session, record, |_| vec![record.clone()]).unwrap();
    let one = all.into_iter().next().unwrap();
    let place = one.what.unwrap().places.remove(0);
    (place.not_here, one.waits, one.said)
}

#[test]
fn what_does_not_go_here_waits_for_nothing_until_its_folder_is_chosen() {
    let (room, record) = came();
    let (out, waits, before) = stands(&room, &record);
    assert_eq!((out, waits), (false, true));

    left_out(&room.session, &record, ("notes", "notes")).unwrap();
    let (out, waits, said) = stands(&room, &record);
    assert_eq!((out, waits), (true, false));
    assert_ne!(said, before);

    let looked = Looked::of(&room.session);
    chosen_here(&looked.paths.private(), HERE, ["notes"].into_iter()).unwrap();
    assert!(!stands(&room, &record).0, "the person changed their mind");
}

#[test]
fn only_a_place_of_the_mirror_that_nobody_chose_is_left_out() {
    let (room, record) = came();
    for (key, place) in [("other", "notes"), ("notes", "other")] {
        let why = left_out(&room.session, &record, (key, place)).unwrap_err();
        assert_eq!(why.code, "gone");
    }
    let at = room.folder("notes");
    room.gives("notes", &at, &["out"]);
    let why = left_out(&room.session, &record, ("notes", "notes")).unwrap_err();
    assert_eq!(why.code, "gone");
}

#[test]
fn the_folder_is_asked_for_what_the_mirror_does_there_and_the_plugin_may() {
    let (room, record) = came();
    let looked = Looked::of(&room.session);
    let asked = sheet(&looked, &record, "notes", "notes").unwrap();
    assert_eq!(asked.uses.iter().count(), 1);
    let none = sheet(&looked, &holding(&[]), "notes", "notes").unwrap_err();
    assert_eq!(none.code, "stopped");
    let gone = sheet(&looked, &record, "notes", "other").unwrap_err();
    assert_eq!(gone.code, "gone");
}
