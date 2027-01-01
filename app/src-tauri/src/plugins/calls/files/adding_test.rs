use tisty_core::Op;
use tisty_plugin::calls::files::FileForm;
use tisty_plugin::record::Installed;
use tisty_plugin::trust::Provenance;

use super::*;
use crate::plugins::asking::files::LISTS_WITHIN;
use crate::plugins::asking::files::attached_testing::{Room, plugin};
use crate::plugins::door::pass::testing::passing;
use crate::plugins::kept::synced::whose;

const SEES: &[&str] = &["files.add", "files.attached", "files.attached-content"];

fn brings(room: &Room, record: &Installed, name: &str, words: &str) -> Brought {
    let pass = passing(record);
    let seen = Kept {
        session: &room.session,
        pass: &pass,
        stopped: &|| false,
        within: LISTS_WITHIN,
    };
    kept(&seen, name, words.as_bytes()).unwrap()
}

fn other_hand(of: &Installed) -> Provenance {
    match of.provenance {
        Provenance::Loose => Provenance::Reviewed,
        _ => Provenance::Loose,
    }
}

fn is_kept(room: &Room, at: &str) -> bool {
    let now = held(&room.session);
    now.state.kept.contains_key(at) && now.paths.data().join(at).is_file()
}

#[test]
fn a_plugin_sees_what_it_brought_and_nobody_else_does() {
    let room = Room::new();
    room.indexed();
    let album = plugin(SEES);
    let board = Installed {
        id: "board".to_owned(),
        ..plugin(SEES)
    };
    let one = brings(&room, &album, "list.txt", "Bread");
    let at = one.kept.at.as_str();
    assert!(one.new && is_kept(&room, at));
    let read = |who| room.read(who, at, FileForm::Text);
    assert_eq!(read(&album).as_deref(), Ok("list.txt: Bread"));
    assert_eq!(read(&board), Err(Refused::Missing));
    let by_hand = Installed {
        provenance: other_hand(&album),
        ..plugin(SEES)
    };
    assert_eq!(read(&by_hand), Err(Refused::Missing));
    let own = brings(&room, &by_hand, "list.txt", "Bread");
    assert!(own.new && room.read(&by_hand, &own.kept.at, FileForm::Text).is_ok());
    assert_eq!(
        room.read(&album, &own.kept.at, FileForm::Text),
        Err(Refused::Missing)
    );
    assert!(!brings(&room, &album, "list.txt", "Bread").new);
    assert!(brings(&room, &board, "list.txt", "Bread").new);
}

#[test]
fn what_the_person_had_stays_when_what_was_brought_is_taken_back() {
    let room = Room::new();
    let had = room.file("list.txt", b"Bread");
    let one = brings(&room, &plugin(SEES), "list.txt", "Bread");
    assert!(one.new && one.kept.at != had);
    undone(&room.session, &one.kept.at).unwrap();
    assert!(is_kept(&room, &had) && !is_kept(&room, &one.kept.at));
    assert!(held(&room.session).state.brought.is_empty());
}

#[test]
fn it_is_not_taken_back_once_something_uses_it() {
    let room = Room::new();
    let one = brings(&room, &plugin(SEES), "list.txt", "Bread");
    room.doc(&one.kept.at, None);
    let refused = undone(&room.session, &one.kept.at).unwrap_err();
    assert_eq!(refused.code, "stillReferenced");
    assert!(is_kept(&room, &one.kept.at));
}

#[test]
fn it_is_signed_by_the_plugin_that_brought_it() {
    for (provenance, came) in [
        (Provenance::Reviewed, "plugin"),
        (Provenance::Loose, "plugin-by-hand"),
    ] {
        let room = Room::new();
        let who = Installed {
            provenance,
            ..plugin(SEES)
        };
        let one = brings(&room, &who, "list.txt", "Bread");
        let store = held(&room.session).paths.store().to_path_buf();
        let all = tisty_core::store::read_all(&store).unwrap();
        let told = all.iter().find_map(|event| match &event.op {
            Op::AttachKept { d } if d.at == one.kept.at => {
                Some((event.via.clone(), d.came.clone()))
            }
            _ => None,
        });
        assert_eq!(
            told,
            Some((Some("plugin:viewer".into()), Some(came.into())))
        );
        let read = tisty_core::cache::project(&store, held(&room.session).paths.cache()).unwrap();
        assert_eq!(read.brought.get(&one.kept.at).unwrap(), &whose(&who));
    }
}

#[test]
fn a_file_of_a_place_keeps_its_ending_and_one_of_variables_stays_out() {
    let may = |at: &str, name: &str| may_be_brought(Path::new(at), name).map_err(|one| one.why);
    assert_eq!(may("notes/Trip.PDF", "trip 2026.pdf"), Ok(()));
    assert_eq!(may("notes/LICENSE", "license"), Ok(()));
    for (at, name) in [
        ("notes/setup.toml", "setup.txt"),
        ("notes/setup.toml", "setup"),
        ("notes/setup", "setup.md"),
    ] {
        assert_eq!(may(at, name), Err(Refused::Invalid), "{at} {name}");
    }
    for at in [".env", "notes/.env.local", "notes/prod.env"] {
        let name = at.rsplit('/').next().unwrap();
        assert_eq!(may(at, name), Err(Refused::Unfit), "{at}");
    }
}

#[test]
fn a_plugin_brings_so_much_a_day_and_no_more() {
    let day = Added::default();
    let now = Instant::now();
    let large = BYTES_ADDED_A_DAY / 4;
    for _ in 0..4 {
        assert_eq!(day.fits("album", large, now), Ok(()));
    }
    assert_eq!(day.fits("album", 1, now), Err(Refused::Full));
    day.give_back("album", large, now);
    assert_eq!(day.fits("album", large, now), Ok(()));
    assert_eq!(day.fits("board", 1, now), Ok(()));
    assert_eq!(day.fits("album", 1, now + DAY), Ok(()));
    for _ in 1..MOST_ADDED_A_DAY {
        assert_eq!(day.fits("board", 0, now), Ok(()));
    }
    assert_eq!(day.fits("board", 0, now), Err(Refused::Full));
}
