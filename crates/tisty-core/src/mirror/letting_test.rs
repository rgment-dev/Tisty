use std::panic::{AssertUnwindSafe, catch_unwind};

use super::*;
use crate::mirror::parted::tests::{HERE, LIST, Room, SETTINGS, THEME, Then, room};

const NONE: LetsGo<'static> = &|_| Ok(());

fn three() -> Room {
    let mut room = room();
    for (doc, file) in [("a", "a.md"), ("b", "b.md"), ("c", "c.md")] {
        room.thing(doc, file, None, &format!("{doc}\n"));
    }
    room.round();
    room
}

fn of(doc: &str) -> (Pause, bool) {
    let what = Pause {
        mirror: "m".into(),
        doc: Some(doc.into()),
        place: None,
    };
    (what, true)
}

fn go(room: &Room, docs: &[&str], lets: LetsGo<'_>) -> Result<Vec<Act>, Halted> {
    let parts: Vec<_> = docs.iter().map(|doc| of(doc)).collect();
    let roots = BTreeMap::from([("m/out".to_owned(), room.root.clone())]);
    let told = let_go(&room.home, HERE, &parts, &roots, lets)?;
    Ok(told.into_iter().map(|one| one.act).collect())
}

fn there(room: &Room) -> [bool; 3] {
    ["a.md", "b.md", "c.md"].map(|one| room.there(one))
}

/// Does it right before file `n` is touched, or once all are.
fn before(n: usize, does: impl FnOnce() + 'static) {
    crate::cache::step_in("mirror batch", move || match n {
        0 => does(),
        _ => before(n - 1, does),
    });
}

#[test]
fn one_that_cannot_go_keeps_them_all_with_the_book_as_it_was() {
    let room = three();
    room.change(|book| book.pause_aside(of("c").0, true));
    let was = room.open();
    let at = room.root.join("b.md");
    before(1, {
        let at = at.clone();
        move || {
            std::fs::remove_file(&at).unwrap();
            std::fs::create_dir(&at).unwrap();
        }
    });
    let told = go(&room, &["a", "b", "c"], NONE).unwrap_err();
    let Halted::Stopped(stopped) = told else {
        panic!("{told:?}");
    };
    assert_eq!((&stopped.at, stopped.left), (&at, false));
    assert_eq!((there(&room), room.open()), ([true; 3], was));

    std::fs::remove_dir(&at).unwrap();
    room.file("b.md", "b\n");
    assert_eq!(go(&room, &["a", "b", "c"], NONE), Ok(vec![Act::Leave; 3]));
    assert_eq!((there(&room), room.open().rows().count()), ([false; 3], 0));
}

#[test]
fn what_is_not_given_any_more_when_its_turn_comes_keeps_them_all() {
    let room = three();
    let was = room.open();
    let asked = std::cell::Cell::new(0);
    let lets = |row: &Row| {
        asked.set(asked.get() + usize::from(row.doc == "b"));
        match asked.get() > 1 {
            true => Err(Why::Unagreed),
            false => Ok(()),
        }
    };
    assert!(matches!(
        go(&room, &["a", "b"], &lets),
        Err(Halted::Stopped(_))
    ));
    assert_eq!((there(&room), room.open()), ([true; 3], was));
}

#[test]
fn two_pieces_of_one_file_go_together_and_leave_it_as_it_was() {
    for start in [None, Some(SETTINGS)] {
        for docs in [&["v", "i"][..], &["v"], &["i"]] {
            let mut room = room();
            if let Some(start) = start {
                room.file("s.json", start);
            }
            room.part("v", "s.json", THEME, "\"dark\"");
            room.part("i", "s.json", LIST, "\"ours\"");
            room.round();
            assert_eq!(go(&room, docs, NONE), Ok(vec![Act::Leave; docs.len()]));
            let now = room.there("s.json").then(|| room.read("s.json"));
            assert_eq!(room.open().rows().count(), 2 - docs.len());
            match docs.len() {
                2 => assert_eq!(now.as_deref(), start),
                _ => {
                    let rest = ["v", "i"].into_iter().find(|one| !docs.contains(one));
                    assert_eq!(go(&room, &[rest.unwrap()], NONE), Ok(vec![Act::Leave]));
                    let now = room.there("s.json").then(|| room.read("s.json"));
                    assert_eq!(now.as_deref(), start, "{docs:?}");
                }
            }
        }
    }
}

fn mixed() -> Room {
    let mut room = room();
    room.file("s.json", SETTINGS);
    room.thing("a", "a.md", None, "a\n");
    room.part("v", "s.json", THEME, "\"dark\"");
    room.part("i", "s.json", LIST, "\"ours\"");
    room.round();
    room
}

#[test]
fn cut_halfway_the_next_round_gives_everything_back() {
    for n in 0..=2 {
        let room = mixed();
        let (was, text) = (room.open(), room.read("s.json"));
        before(n, || panic!("the light went off"));
        let all = ["a", "v", "i"];
        assert!(catch_unwind(AssertUnwindSafe(|| go(&room, &all, NONE))).is_err());

        room.stood_with(&mut Then(None::<fn()>));
        assert!(room.there("a.md"), "cut before {n}");
        assert_eq!(room.read("s.json"), text, "cut before {n}");
        let now = room.open();
        assert!(now.rows().eq(was.rows()), "cut before {n}");
        assert!(now.stands_still(&of("a").0), "nothing writes it meanwhile");
        assert_eq!(go(&room, &all, NONE), Ok(vec![Act::Leave; 3]));
        assert_eq!(room.read("s.json"), SETTINGS);
    }
}

/// Cut once its `n` files are gone and before the book says so.
fn cut_at_the_end(room: &Room, n: usize, docs: &[&str]) {
    let home = room.home.clone();
    before(n, move || {
        for one in std::fs::read_dir(&home).unwrap().flatten() {
            if one.file_name().to_string_lossy().starts_with("turn-") {
                std::fs::write(one.path().join("note.json"), "").unwrap();
            }
        }
        panic!("the light went off");
    });
    assert!(catch_unwind(AssertUnwindSafe(|| go(room, docs, NONE))).is_err());
    room.stood_with(&mut Then(None::<fn()>));
}

#[test]
fn pieces_taken_right_before_a_cut_are_known_to_be_gone() {
    let room = mixed();
    cut_at_the_end(&room, 2, &["a", "v", "i"]);
    assert!(room.read("s.json") == SETTINGS && !room.there("a.md"));
    assert_eq!(
        room.open().rows().filter(|row| row.part.is_some()).count(),
        0
    );
}

#[test]
fn one_taken_over_from_another_that_goes_too_is_known_to_be_gone_after_a_cut() {
    let mut room = room();
    room.file("s.json", SETTINGS);
    room.part("a", "s.json", LIST, "\"same\"");
    room.part("b", "s.json", LIST, "\"same\"");
    room.round();
    cut_at_the_end(&room, 1, &["a", "b"]);
    assert_eq!(
        (room.read("s.json").as_str(), room.open().rows().count()),
        (SETTINGS, 0)
    );
}

#[test]
fn one_the_person_changed_stays_and_the_others_go() {
    let room = three();
    room.file("b.md", "mine\n");
    let told = go(&room, &["a", "b", "c"], NONE).unwrap();
    assert_eq!(told, [Act::Leave, Act::Wait(Why::Behind), Act::Leave]);
    assert_eq!(there(&room), [false, true, false]);
    assert_eq!(room.read("b.md"), "mine\n");
}

#[test]
fn a_disk_that_goes_away_meanwhile_has_its_files_back_once_it_returns() {
    let room = three();
    let rows = room.open().rows().count();
    let (root, away) = (room.root.clone(), room.root.with_file_name("away"));
    before(1, {
        let (root, away) = (root.clone(), away.clone());
        move || std::fs::rename(root, away).unwrap()
    });
    let told = go(&room, &["a", "b"], NONE);
    assert!(matches!(told, Err(Halted::Stopped(one)) if one.left));
    std::fs::rename(&away, &root).unwrap();
    assert_eq!(there(&room), [false, true, true]);

    room.stood_with(&mut Then(None::<fn()>));
    assert_eq!(
        (there(&room), room.open().rows().count()),
        ([true; 3], rows)
    );
}

#[test]
fn what_two_of_them_name_is_told_and_taken_once() {
    let room = three();
    let every = (
        Pause {
            doc: None,
            ..of("a").0
        },
        true,
    );
    let roots = BTreeMap::from([("m/out".to_owned(), room.root.clone())]);
    let parts = [of("a"), every];
    let what = parts.clone().map(|(one, _)| one);
    let seen = foresee_let_go(&room.home, &room.open(), &what, &roots, NONE);
    let told = let_go(&room.home, HERE, &parts, &roots, NONE).unwrap();
    assert_eq!((told.len(), &told), (3, &seen));
}

#[test]
fn a_file_the_turn_never_reached_is_still_known_when_another_has_yet_to_go_back() {
    let room = three();
    let (root, away) = (room.root.clone(), room.root.with_file_name("away"));
    before(1, {
        let (root, away) = (root.clone(), away.clone());
        move || std::fs::rename(root, away).unwrap()
    });
    assert!(go(&room, &["a", "b"], NONE).is_err());
    let parts = [of("a").0];
    let roots = BTreeMap::from([("m/out".to_owned(), room.root.clone())]);
    std::fs::rename(&away, &root).unwrap();
    let seen = foresee_let_go(&room.home, &room.open(), &parts, &roots, NONE);
    assert_eq!(seen[0].act, Act::Wait(Why::Moving));

    room.file("b.md", "mine\n");
    let rows = room.open().rows().count();
    assert!(going(&room.home, HERE).unwrap().left.is_empty());
    assert_eq!(
        (there(&room), room.open().rows().count()),
        ([true; 3], rows)
    );
}
