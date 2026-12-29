use serde_json::json;
use ulid::Ulid;

use super::super::tests::{Room, organizer, room, within as only};
use super::*;

fn makes(room: &Room, who: &Installed, args: &Value) -> Result<Made, Fault> {
    made(&room.session, who, &read(args).unwrap(), &|| false)
}

fn folders(room: &Room) -> usize {
    held(&room.session).state.folders.len()
}

#[test]
fn a_folder_is_made_once_and_undone_only_while_it_is_empty() {
    let room = room();
    let args = json!({ "name": "Trips", "icon": "map" });
    let first = makes(&room, &organizer(), &args).unwrap();
    assert!(first.new);
    let again = makes(&room, &organizer(), &args).unwrap();
    assert_eq!((again.id, again.new), (first.id, false));
    assert_eq!(folders(&room), 1);

    let (doc, _) = room.doc_in("Kept.\n", Some(first.id));
    let why = undone(&room.session, first.id).unwrap_err();
    assert_eq!(why.code, "undoChanged");
    room.does(Op::DocDelete { id: doc });
    undone(&room.session, first.id).unwrap();
    assert_eq!(folders(&room), 0);
    assert!(undone(&room.session, first.id).is_err());
}

#[test]
fn a_plugin_kept_to_a_folder_makes_none_out_of_it() {
    let room = room();
    let at = room.folder_in("Trips", None);
    let other = room.folder_in("Mine", None);
    let who = only(at);
    for args in [
        json!({ "name": "x" }),
        json!({ "name": "x", "folder": other.to_string() }),
        json!({ "name": "x", "folder": Ulid::generate().to_string() }),
    ] {
        let why = makes(&room, &who, &args).err().unwrap().why;
        assert_eq!(why, Refused::Missing, "{args}");
    }
    let made = makes(
        &room,
        &who,
        &json!({ "name": "x", "folder": at.to_string() }),
    )
    .unwrap();
    assert_eq!(held(&room.session).state.folders[&made.id].parent, Some(at));
}

#[test]
fn a_name_an_icon_or_a_hue_that_tisty_does_not_have_is_told_and_makes_nothing() {
    let room = room();
    for (field, args) in [
        ("name", json!({ "name": "a/b" })),
        ("name", json!({ "name": "  " })),
        ("icon", json!({ "name": "a", "icon": "no-such-icon" })),
        ("hue", json!({ "name": "a", "hue": "no-such-hue" })),
    ] {
        let Ok(asked) = read::<DocsCreateFolder>(&args) else {
            continue;
        };
        let fault = made(&room.session, &organizer(), &asked, &|| false)
            .err()
            .unwrap();
        assert_eq!(fault.data.unwrap()["field"], field);
    }
    assert_eq!(folders(&room), 0);
}
