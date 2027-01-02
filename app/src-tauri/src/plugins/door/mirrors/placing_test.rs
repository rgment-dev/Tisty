use serde_json::json;
use tisty_plugin::calls::files::PlaceUse;

use super::*;
use crate::plugins::kept::mirrors::here::tests::{EVERY, HERE, Room, holding, to};
use crate::plugins::kept::placed::chosen_here;
use crate::plugins::running::mirrors::in_settings::told_of;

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

#[test]
fn what_another_program_obeys_or_runs_is_asked_for_too_and_what_brings_files_is_left_to_its_plugin()
{
    let mut room = Room::new();
    let record = holding(&[EVERY, &["mirror.obeyed", "mirror.runnable"]].concat());
    let mut keeps = |key: &str, at: &str, comes: bool| {
        let mut union = to(at);
        union["of"] = json!({ "tags": ["none"] });
        union["ways"] = json!({ "out": !comes, "back": comes });
        if comes {
            union["comes"] = json!(true);
            union["of"] = json!({});
        }
        room.keeps_as(key, &record, union);
    };
    keeps("plain", "{title}.md", false);
    keeps("obeyed", "CLAUDE.md", false);
    keeps("runs", "{title}.ps1", false);
    keeps("comes", "", true);
    let looked = Looked::of(&room.session);
    let uses = |key: &str| {
        let asked = sheet(&looked, &record, key, "notes");
        asked.map(|one| one.uses.iter().copied().collect::<Vec<_>>())
    };
    assert_eq!(uses("plain").unwrap(), [PlaceUse::Out]);
    assert_eq!(uses("obeyed").unwrap(), [PlaceUse::Out, PlaceUse::Obeyed]);
    assert_eq!(uses("runs").unwrap(), [PlaceUse::Out, PlaceUse::Runnable]);
    let asked = sheet(&looked, &holding(EVERY), "runs", "notes").unwrap();
    assert!(asked.uses.iter().copied().eq([PlaceUse::Out]), "it may not");
    assert_eq!(uses("comes").unwrap_err().code, "stopped");
}

#[test]
fn a_folder_chosen_again_is_asked_for_all_that_was_done_in_the_one_before() {
    let mut room = Room::new();
    let record = holding(&[EVERY, &["mirror.runnable"]].concat());
    let mut comes = to("");
    comes["of"] = json!({});
    comes["ways"] = json!({ "out": false, "back": true });
    comes["comes"] = json!(true);
    room.keeps_as("comes", &record, comes);
    let mut goes = to("{title}.md");
    goes["ways"] = json!({ "out": true, "back": false });
    goes["of"] = json!({ "tags": ["none"] });
    room.keeps_as("goes", &record, goes);
    let asked = |room: &Room, record: &Installed, key: &str| {
        let asked = sheet(&Looked::of(&room.session), record, key, "notes")?;
        let uses: Vec<_> = asked.uses.iter().copied().collect();
        let endings = asked.endings.0.into_iter().flatten();
        let endings: Vec<_> = endings.map(|one| one.as_str().to_owned()).collect();
        Answer::Ok((uses, endings))
    };
    assert!(asked(&room, &record, "comes").is_err(), "nobody said which");

    room.brings_only("txt");
    let (out, back) = (PlaceUse::Out, PlaceUse::In);
    let only = || vec!["txt".to_owned()];
    assert_eq!(
        asked(&room, &record, "goes").unwrap(),
        (vec![out, back], only())
    );
    assert_eq!(
        asked(&room, &record, "comes").unwrap(),
        (vec![back, out], only())
    );

    room.gives("notes", &room.folder("notes"), &["out", "runnable"]);
    let runs = PlaceUse::Runnable;
    assert_eq!(
        asked(&room, &record, "goes").unwrap(),
        (vec![out, runs], vec![])
    );
    let less = holding(EVERY);
    assert_eq!(asked(&room, &less, "goes").unwrap(), (vec![out], vec![]));
}
