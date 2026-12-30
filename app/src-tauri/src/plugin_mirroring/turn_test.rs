use std::cell::{Cell, RefCell};
use std::process::{Command, Stdio};

use serde_json::json;
use tisty_core::api::syncing::mirror::{Act, Grant, Pause, Shape, Target, Union};
use tisty_core::event::{DocAdd, Filed, FolderAdd, Said, Way, Whence};
use tisty_core::model::FolderId;
use tisty_core::selecting::Selection;
use tisty_core::{Op, Paths};
use ulid::Ulid;

use super::*;
use crate::housed::Housed;

const MACHINE: &str = "dev_here";
const HOUSE: &str = "TISTY_MIRROR_ROOM";
const WRITES: &str = "TISTY_MIRROR_WRITES";
const BOTH: Ways = Ways {
    out: true,
    back: true,
};
const OUT_ALONE: Ways = Ways {
    out: true,
    back: false,
};

struct Room {
    session: Mutex<Session>,
    at: PathBuf,
    folder: FolderId,
    ways: Ways,
}

fn whose() -> Whose {
    Whose {
        plugin: "one.example".into(),
        loose: false,
    }
}

fn holding(permissions: &[&str]) -> Installed {
    let granted: Vec<_> = permissions
        .iter()
        .map(|id| json!({ "id": id, "required": false, "reach": "everything" }))
        .collect();
    let record = json!({
        "id": "one.example", "name": "One", "version": "1.0.0", "api": "1.1.0",
        "print": "abc", "provenance": "reviewed", "declared": granted, "granted": granted,
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}

// The permissions of the mirrors wait for the whole of 1.1, so two that do not stand in for them.
fn opened(state: &State, record: &Installed, over: Over<'_>, permission: &str) -> bool {
    let stands_in = match permission {
        OUT => "tasks.read",
        _ => "docs.write",
    };
    match over {
        Over::Nothing => may(state, record, over, stands_in),
        _ if stands_in == "tasks.read" => holds(record, stands_in),
        over => may(state, record, over, stands_in),
    }
}

fn every_way() -> Installed {
    holding(&[
        "docs.read",
        "docs.write",
        "tasks.read",
        "mirror.out",
        "mirror.in",
    ])
}

impl Room {
    fn at(at: &Path, ways: Ways) -> Self {
        let paths = Paths::new(at.join("data"), at.join("config"));
        std::fs::create_dir_all(paths.docs()).unwrap();
        std::fs::create_dir_all(at.join("out")).unwrap();
        let session = Mutex::new(Session::at(paths).unwrap());
        let known = held(&session).state.folders.keys().next().copied();
        let folder = known.unwrap_or_else(|| {
            let id = Ulid::generate();
            let d = FolderAdd {
                name: "Notes".into(),
                order: "a0".into(),
                parent: None,
                icon: None,
                color: None,
                computer: None,
            };
            held(&session).commit(Op::FolderAdd { id, d }).unwrap();
            id
        });
        let at = at.to_owned();
        Self {
            session,
            at,
            folder,
            ways,
        }
    }

    fn new(ways: Ways) -> Housed<Self> {
        Housed::new(|at| {
            let room = Self::at(at, ways);
            room.set();
            room.agree();
            room
        })
    }

    fn union(&self) -> Union {
        Union {
            of: Selection {
                folder: Some(self.folder),
                ..Selection::default()
            },
            to: vec![Target {
                place: "notes".into(),
                at: "{title}.md".into(),
                when: Default::default(),
                form: Shape::default(),
                part: None,
            }],
            ways: self.ways,
            asks: Ways::default(),
            elsewhere: false,
            first: false,
            born: None,
        }
    }

    fn sets(&self, union: Option<Union>) {
        let mut now = held(&self.session);
        let by = now.store.device().clone();
        let all = vec![("notes".to_owned(), union)];
        let ops = now
            .state
            .mirroring(&by, jiff::Timestamp::now(), &whose(), all)
            .unwrap();
        now.commit_all(ops).unwrap();
    }

    fn set(&self) {
        self.sets(Some(self.union()));
    }

    fn agree(&self) {
        let (name, said) = {
            let now = held(&self.session);
            let one = now.state.mirrors().next().unwrap();
            (one.name(), one.print())
        };
        let grant = Grant {
            said,
            ..Grant::default()
        };
        self.book(|book| book.grant(&name, Some(grant)));
    }

    fn book<T>(&self, how: impl FnOnce(&mut Book) -> T) -> T {
        Book::change(&self.home(), MACHINE, how).unwrap()
    }

    fn home(&self) -> PathBuf {
        home(&held(&self.session).paths)
    }

    fn doc(&self, body: &str) -> DocId {
        let mut now = held(&self.session);
        let made = docs::create(&now.paths.docs(), &now.config.device_id, body).unwrap();
        let id = Ulid::generate();
        let d = DocAdd {
            file: made.id.clone(),
            order: made.id,
            said: Some(Said::of(body)),
            folder: Some(self.folder),
            ..DocAdd::default()
        };
        now.words_from(Whence::by(Way::Typed), |now| {
            now.commit(Op::DocAdd { id, d })
        })
        .unwrap();
        id
    }

    fn body(&self, id: DocId) -> String {
        let now = held(&self.session);
        docs::read(&now.paths.docs(), &now.state.docs[&id].file).unwrap()
    }

    fn types(&self, id: DocId, body: &str) {
        let mut now = held(&self.session);
        let file = now.state.docs[&id].file.clone();
        let print = docs::print_of_text(&docs::read(&now.paths.docs(), &file).unwrap());
        now.words_from(Whence::by(Way::Typed), |now| {
            crate::answers::laying::written_by_hand(now, file, body.into(), None, Some(print))
        })
        .unwrap();
    }

    fn place(&self) -> PathBuf {
        self.at.join("out")
    }

    fn says(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.place().join(name)).ok()
    }

    fn writes(&self, name: &str, words: &str) {
        std::fs::write(self.place().join(name), words).unwrap();
    }

    /// A turn that wrote a file and was cut before it ended.
    fn cut(&self, name: &str, root: &Path, was: Option<&str>) {
        let turn = self.home().join("turn-1");
        std::fs::create_dir_all(&turn).unwrap();
        let at = self.place().join(name);
        let print = |words: &str| tisty_core::api::syncing::linked::printed(words.as_bytes());
        let will = self.says(name).map(|now| print(&now));
        let step = json!({ "root": root, "at": at, "was": was.map(print), "will": will });
        let note = json!({ "v": 1, "steps": [step] });
        std::fs::write(turn.join("note.json"), note.to_string()).unwrap();
        if let Some(was) = was {
            std::fs::write(turn.join("0"), was).unwrap();
        }
    }

    fn round_with(
        &self,
        standing: &dyn Fn(&Whose) -> Option<Installed>,
        places: &dyn Fn(&Installed, &str, Ways) -> Result<Place, Why>,
    ) -> Told {
        let ran = round(&Ground {
            session: &self.session,
            machine: MACHINE,
            standing,
            before: &|_, _| Ok(()),
            may: &opened,
            wrote: &|_| (),
            places,
            lets: &|_, _, _, _| Ok(()),
        });
        match ran {
            Ran::Done(told) => told,
            other => panic!("{other:?}"),
        }
    }

    fn here(&self) -> Result<Place, Why> {
        Ok(Place {
            root: self.place(),
            plain: false,
        })
    }

    fn round(&self) -> Told {
        self.round_with(&|_| Some(every_way()), &|_, _, _| self.here())
    }

    fn acts(&self) -> Vec<Act> {
        self.round().stood.into_iter().map(|one| one.act).collect()
    }
}

fn acts(told: Told) -> Vec<Act> {
    told.stood.into_iter().map(|one| one.act).collect()
}

fn whys(told: &Told) -> Vec<Why> {
    told.held.iter().map(|one| one.why).collect()
}

#[test]
fn what_is_written_on_either_side_is_on_the_other_after_a_round() {
    let room = Room::new(BOTH);
    let id = room.doc("# One\n\nFirst.\n");
    assert_eq!(room.acts(), [Act::Write]);
    assert_eq!(room.says("One.md").unwrap(), "# One\n\nFirst.\n");
    room.types(id, "# One\n\nSecond.\n");
    assert_eq!(room.acts(), [Act::Write]);
    assert_eq!(room.says("One.md").unwrap(), "# One\n\nSecond.\n");
    room.writes("One.md", "# One\n\nThird.\n");
    assert_eq!(room.acts(), [Act::Bring]);
    assert_eq!(room.body(id), "# One\n\nThird.\n");
    assert_eq!(room.acts(), [Act::Rest]);
}

#[test]
fn the_window_is_told_of_a_document_that_took_words_from_outside_and_of_no_other() {
    let room = Room::new(BOTH);
    let id = room.doc("# One\n\nFirst.\n");
    room.doc("# Two\n\nFirst.\n");
    let told = RefCell::new(Vec::new());
    let ran = || {
        round(&Ground {
            session: &room.session,
            machine: MACHINE,
            standing: &|_| Some(every_way()),
            before: &|_, _| Ok(()),
            may: &opened,
            wrote: &|one| told.borrow_mut().push(one),
            places: &|_, _, _| room.here(),
            lets: &|_, _, _, _| Ok(()),
        })
    };
    ran();
    assert!(told.borrow().is_empty());
    room.writes("One.md", "# One\n\nTheirs.\n");
    ran();
    let file = held(&room.session).state.docs[&id].file.clone();
    let one = Stirred::of(&file, "# One\n\nFirst.\n", "# One\n\nTheirs.\n");
    assert_eq!(*told.borrow(), [one]);
}

#[test]
fn words_from_outside_are_told_as_such_and_what_the_document_said_is_kept() {
    let room = Room::new(BOTH);
    let id = room.doc("# One\n\nFirst.\n");
    room.round();
    room.writes("One.md", "# One\n\nTheirs.\n");
    room.round();
    let now = held(&room.session);
    let kept = &now.state.docs[&id];
    let signs = tisty_core::model::Hand::Mirror("one.example/notes/notes".into());
    assert!(kept.hands.contains(&signs), "{:?}", kept.hands);
    let was = docs::print_of_text("# One\n\nFirst.\n");
    let before = tisty_core::history::read(now.paths.data(), &kept.file, &was);
    assert_eq!(before.unwrap(), "# One\n\nFirst.\n");
}

#[test]
fn a_plugin_that_is_off_leaves_all_as_it_is_on_both_sides() {
    let room = Room::new(BOTH);
    let id = room.doc("# One\n\nFirst.\n");
    room.round();
    room.types(id, "# One\n\nSecond.\n");
    let told = room.round_with(&|_| None, &|_, _, _| panic!("no folder is looked for"));
    assert!(told.stood.is_empty() && told.files.is_empty());
    assert_eq!(whys(&told), [Why::Paused]);
    assert_eq!(room.says("One.md").unwrap(), "# One\n\nFirst.\n");
    assert_eq!(
        room.acts(),
        [Act::Write],
        "on again, it goes on where it was"
    );
}

#[test]
fn a_plugin_put_out_between_the_look_and_the_write_writes_nothing() {
    let room = Room::new(BOTH);
    room.doc("# One\n\nFirst.\n");
    let seen = Cell::new(0);
    let told = room.round_with(
        &|_| {
            seen.set(seen.get() + 1);
            (seen.get() == 1).then(every_way)
        },
        &|_, _, _| room.here(),
    );
    assert_eq!(acts(told), [Act::Wait(Why::Paused)]);
    assert!(seen.get() > 1);
    assert_eq!(room.says("One.md"), None);
}

#[test]
fn one_put_out_once_it_was_let_go_on_still_brings_nothing() {
    let room = Room::new(BOTH);
    let id = room.doc("# One\n\nFirst.\n");
    room.round();
    room.writes("One.md", "# One\n\nTheirs.\n");
    let seen = Cell::new(0);
    let told = room.round_with(
        &|_| {
            seen.set(seen.get() + 1);
            (seen.get() < 3).then(every_way)
        },
        &|_, _, _| room.here(),
    );
    assert_eq!(acts(told), [Act::Wait(Why::Paused)]);
    assert_eq!(seen.get(), 3);
    assert_eq!(room.body(id), "# One\n\nFirst.\n");
}

#[test]
fn a_permission_taken_back_stops_it_before_and_halfway() {
    let room = Room::new(BOTH);
    room.doc("# One\n\nFirst.\n");
    let fewer = || holding(&["docs.read", "docs.write", "mirror.out", "mirror.in"]);
    let told = room.round_with(&|_| Some(fewer()), &|_, _, _| room.here());
    assert_eq!(acts(told), [Act::Wait(Why::NotOut)]);
    assert_eq!(room.says("One.md"), None);
    let told = room.round_with(&|_| Some(holding(&["docs.read"])), &|_, _, _| room.here());
    assert_eq!(whys(&told), [Why::Unagreed]);
    assert_eq!(acts(told), []);
    let seen = Cell::new(0);
    let halfway = |_: &Whose| {
        seen.set(seen.get() + 1);
        Some(if seen.get() == 1 {
            every_way()
        } else {
            fewer()
        })
    };
    let told = room.round_with(&halfway, &|_, _, _| room.here());
    assert_eq!(acts(told), [Act::Wait(Why::Unagreed)]);
    assert_eq!(room.says("One.md"), None);
}

#[test]
fn a_folder_it_stops_seeing_halfway_is_written_no_more_though_the_document_is_seen() {
    let room = Room::new(BOTH);
    let id = room.doc("# One\n\nFirst.\n");
    let below = Ulid::generate();
    let d = FolderAdd {
        name: "Below".into(),
        order: "a0".into(),
        parent: Some(room.folder),
        icon: None,
        color: None,
        computer: None,
    };
    let moved = Filed {
        folder: Some(Some(below)),
        page_of: None,
        order: None,
    };
    let ops = [Op::FolderAdd { id: below, d }, Op::DocMove { id, d: moved }];
    held(&room.session).commit_all(ops.into()).unwrap();
    let mut less = serde_json::to_value(every_way()).unwrap();
    for all in ["declared", "granted"] {
        less[all][0]["reach"] = json!({ "folder": below.to_string() });
    }
    let less = Installed::read(less.to_string().as_bytes()).unwrap();
    let kept = held(&room.session).state.docs[&id].clone();
    assert!(reached(
        &held(&room.session).state,
        &less,
        &kept,
        "docs.write"
    ));
    let seen = Cell::new(0);
    let halfway = |_: &Whose| {
        seen.set(seen.get() + 1);
        Some(match seen.get() {
            1 => every_way(),
            _ => less.clone(),
        })
    };
    let told = room.round_with(&halfway, &|_, _, _| room.here());
    assert_eq!(acts(told), [Act::Wait(Why::Moving)]);
    assert_eq!(room.says("One.md"), None);
}

/// Without one of its ways, taken from the plugin or from what it may do in the place.
fn with_no(room: &Room, out: bool, in_the_place: bool) -> Vec<Act> {
    let record = match (in_the_place, out) {
        (true, _) => every_way(),
        (false, true) => holding(&["docs.read", "docs.write"]),
        (false, false) => holding(&["docs.read", "tasks.read"]),
    };
    let gives = |_: &Installed, _: &str, ways: Ways| {
        let lacks = if out { ways.out } else { ways.back };
        match in_the_place && lacks {
            true => Err(Why::Unagreed),
            false => room.here(),
        }
    };
    acts(room.round_with(&|_| Some(record.clone()), &gives))
}

#[test]
fn what_is_taken_back_stops_its_way_alone_and_nothing_is_lost_once_it_is_given_again() {
    const BASE: &str = "# One\n\nFirst.\n\nSecond.\n";
    const MINE: &str = "# One\n\nMine.\n\nSecond.\n";
    const THEIRS: &str = "# One\n\nFirst.\n\nTheirs.\n";
    const JOINED: &str = "# One\n\nMine.\n\nTheirs.\n";
    let begun = || {
        let room = Room::new(BOTH);
        let id = room.doc(BASE);
        assert_eq!(room.acts(), [Act::Write]);
        (room, id)
    };
    for place in [false, true] {
        let (room, id) = begun();
        room.types(id, MINE);
        assert_eq!(with_no(&room, false, place), [Act::Write], "it goes out");
        assert_eq!(room.says("One.md").unwrap(), MINE);
        room.writes("One.md", JOINED);
        assert_eq!(with_no(&room, false, place), [Act::Wait(Why::NotBack)]);
        assert_eq!(room.body(id), MINE);
        assert_eq!(room.acts(), [Act::Bring]);
        assert_eq!(room.body(id), JOINED);

        let (room, id) = begun();
        room.writes("One.md", THEIRS);
        assert_eq!(with_no(&room, true, place), [Act::Bring], "it comes in");
        assert_eq!(room.body(id), THEIRS);
        room.types(id, JOINED);
        assert_eq!(with_no(&room, true, place), [Act::Wait(Why::NotOut)]);
        assert_eq!(room.says("One.md").unwrap(), THEIRS);
        assert_eq!(room.acts(), [Act::Write]);
        assert_eq!(room.says("One.md").unwrap(), JOINED);

        for out in [false, true] {
            let (room, id) = begun();
            room.types(id, MINE);
            room.writes("One.md", THEIRS);
            assert_eq!(with_no(&room, out, place), [Act::Wait(Why::Both)]);
            assert_eq!(room.body(id), MINE);
            assert_eq!(room.says("One.md").unwrap(), THEIRS);
            assert_eq!(room.acts(), [Act::Weave]);
            assert_eq!(room.body(id), JOINED);
            assert_eq!(room.says("One.md").unwrap(), JOINED);
        }

        let (room, id) = begun();
        room.types(id, "# Other\n\nFirst.\n");
        assert_eq!(with_no(&room, true, place), [Act::Wait(Why::NotOut)]);
        assert_eq!(
            room.says("One.md").as_deref(),
            Some(BASE),
            "nothing is taken away"
        );
        assert_eq!(room.says("Other.md"), None);
    }
}

#[test]
fn while_the_permissions_of_the_mirrors_wait_nothing_moves() {
    let room = Room::new(BOTH);
    room.doc("# One\n\nFirst.\n");
    let ran = round(&Ground {
        session: &room.session,
        machine: MACHINE,
        standing: &|_| Some(every_way()),
        before: &|_, _| Ok(()),
        may: &may,
        wrote: &|_| (),
        places: &|_, _, _| panic!("no folder is looked for"),
        lets: &|_, _, _, _| Ok(()),
    });
    let Ran::Done(told) = ran else {
        panic!("{ran:?}")
    };
    assert!(told.stood.is_empty());
    assert_eq!(whys(&told), [Why::Unagreed]);
}

#[test]
fn a_place_with_no_folder_here_waits_and_one_that_moved_halfway_is_not_written() {
    let room = Room::new(OUT_ALONE);
    room.doc("# One\n\nFirst.\n");
    let told = room.round_with(&|_| Some(every_way()), &|_, _, _| Err(Why::Unchosen));
    assert!(told.stood.is_empty());
    assert_eq!(whys(&told), [Why::Unchosen]);
    let other = room.at.join("other");
    std::fs::create_dir_all(&other).unwrap();
    let looks = Cell::new(0);
    let moves = |_: &Installed, _: &str, _: Ways| {
        looks.set(looks.get() + 1);
        match looks.get() {
            1 => room.here(),
            _ => Ok(Place {
                root: other.clone(),
                plain: false,
            }),
        }
    };
    let told = room.round_with(&|_| Some(every_way()), &moves);
    assert_eq!(acts(told), [Act::Wait(Why::Moved)]);
    assert_eq!(room.says("One.md"), None);
    assert_eq!(std::fs::read_dir(&other).unwrap().count(), 0);
}

#[test]
fn a_place_is_asked_for_only_what_its_mirrors_do_there() {
    let room = Room::new(OUT_ALONE);
    room.doc("# One\n\nFirst.\n");
    let asked = RefCell::new(Vec::new());
    room.round_with(&|_| Some(every_way()), &|_, place, ways| {
        asked.borrow_mut().push((place.to_owned(), ways));
        room.here()
    });
    let all = asked.into_inner();
    assert!(
        all.iter().all(|one| *one == ("notes".into(), OUT_ALONE)),
        "{all:?}"
    );
}

#[test]
fn without_a_yes_on_this_computer_nothing_goes_out() {
    let room = Room::new(OUT_ALONE);
    room.doc("# One\n\nFirst.\n");
    let name = held(&room.session).state.mirrors().next().unwrap().name();
    room.book(|book| book.grant(&name, None));
    assert_ne!(room.acts(), [Act::Write]);
    assert_eq!(room.says("One.md"), None);
}

#[test]
fn a_mirror_taken_away_halfway_writes_nothing_more() {
    let room = Room::new(OUT_ALONE);
    room.doc("# One\n\nFirst.\n");
    let looks = Cell::new(0);
    let told = room.round_with(&|_| Some(every_way()), &|_, _, _| {
        looks.set(looks.get() + 1);
        if looks.get() == 2 {
            room.sets(None);
        }
        room.here()
    });
    assert_eq!(acts(told), [Act::Wait(Why::Unagreed)]);
    assert_eq!(room.says("One.md"), None);
}

#[test]
fn one_taken_away_in_another_tisty_halfway_writes_nothing_more() {
    let room = Room::new(OUT_ALONE);
    room.doc("# One\n\nFirst.\n");
    let other = Room::at(&room.at, OUT_ALONE);
    let looks = Cell::new(0);
    let told = room.round_with(&|_| Some(every_way()), &|_, _, _| {
        looks.set(looks.get() + 1);
        if looks.get() == 2 {
            other.sets(None);
        }
        room.here()
    });
    assert_eq!(acts(told), [Act::Wait(Why::Unagreed)]);
    assert_eq!(room.says("One.md"), None);
}

#[test]
fn a_turn_nobody_can_take_is_told_and_not_taken_for_another_tisty() {
    let room = Room::new(OUT_ALONE);
    room.doc("# One\n\nFirst.\n");
    std::fs::create_dir_all(room.home().join(TURN)).unwrap();
    let ran = round(&Ground {
        session: &room.session,
        machine: MACHINE,
        standing: &|_| Some(every_way()),
        before: &|_, _| Ok(()),
        may: &opened,
        wrote: &|_| (),
        places: &|_, _, _| room.here(),
        lets: &|_, _, _, _| Ok(()),
    });
    assert!(matches!(ran, Ran::Stuck(Stuck::Unread)), "{ran:?}");
    assert_eq!(room.says("One.md"), None);
}

#[test]
fn a_file_its_folder_may_not_have_waits_and_one_barred_halfway_is_not_written() {
    let room = Room::new(OUT_ALONE);
    room.doc("# One\n\nFirst.\n");
    room.doc("# Two\n\nFirst.\n");
    let looks = Cell::new(0);
    let ran = |from: usize| {
        looks.set(0);
        let told = round(&Ground {
            session: &room.session,
            machine: MACHINE,
            standing: &|_| Some(every_way()),
            before: &|_, _| Ok(()),
            may: &opened,
            wrote: &|_| (),
            places: &|_, _, _| room.here(),
            lets: &|_, place, at, ways| {
                assert_eq!((place, ways), ("notes", OUT_ALONE));
                if !at.ends_with("One.md") {
                    return Ok(());
                }
                looks.set(looks.get() + 1);
                match looks.get() >= from {
                    true => Err(Why::Barred),
                    false => Ok(()),
                }
            },
        });
        match told {
            Ran::Done(told) => told,
            other => panic!("{other:?}"),
        }
    };
    let halfway = acts(ran(2));
    assert!(halfway.contains(&Act::Wait(Why::Barred)) && halfway.contains(&Act::Write));
    let laid = ran(1);
    assert_eq!(whys(&laid), [Why::Barred]);
    assert_eq!(acts(laid), [Act::Rest]);
    assert!(room.says("One.md").is_none() && room.says("Two.md").is_some());
}

#[test]
fn a_file_left_halfway_that_cannot_go_back_is_not_written_and_another_is() {
    let room = Room::new(OUT_ALONE);
    room.doc("# One\n\nFirst.\n");
    room.doc("# Two\n\nFirst.\n");
    room.cut("One.md", &room.at.join("gone"), None);
    assert_eq!(room.acts(), [Act::Write]);
    assert!(room.says("One.md").is_none() && room.says("Two.md").is_some());
}

#[test]
fn a_file_left_halfway_that_says_what_its_document_does_brings_nothing_once_it_goes_back() {
    let room = Room::new(BOTH);
    let id = room.doc("# One\n\nSecond.\n");
    room.writes("One.md", "# One\n\nSecond.\n");
    let away = room.at.join("away");
    room.cut("One.md", &away, Some("# One\n\nFirst.\n"));
    assert_eq!(room.acts(), []);

    room.cut("One.md", &room.place(), Some("# One\n\nFirst.\n"));
    room.round();
    assert_eq!(room.says("One.md").unwrap(), "# One\n\nFirst.\n");
    assert_eq!(room.body(id), "# One\n\nSecond.\n");
}

#[test]
fn a_pause_said_halfway_is_heard() {
    let room = Room::new(OUT_ALONE);
    room.doc("# One\n\nFirst.\n");
    let name = held(&room.session).state.mirrors().next().unwrap().name();
    let told = room.round_with(&|_| Some(every_way()), &|_, _, _| {
        room.book(|book| {
            let all = Pause {
                mirror: name.clone(),
                doc: None,
                place: None,
            };
            book.pause(all, true);
        });
        room.here()
    });
    assert_eq!(acts(told), [Act::Wait(Why::Paused)]);
    assert_eq!(room.says("One.md"), None);
}

#[test]
fn what_the_person_typed_meanwhile_is_not_written_over() {
    let room = Room::new(BOTH);
    let id = room.doc("# One\n\nFirst.\n");
    room.round();
    room.writes("One.md", "# One\n\nTheirs.\n");
    let looks = Cell::new(0);
    let told = room.round_with(&|_| Some(every_way()), &|_, _, _| {
        looks.set(looks.get() + 1);
        if looks.get() == 2 {
            room.types(id, "# One\n\nMine.\n");
        }
        room.here()
    });
    assert_eq!(acts(told), [Act::Wait(Why::Moving)]);
    assert_eq!(room.body(id), "# One\n\nMine.\n");
    assert_eq!(room.says("One.md").unwrap(), "# One\n\nTheirs.\n");
}

#[test]
fn words_that_would_make_it_another_kind_of_document_stay_outside() {
    let room = Room::new(BOTH);
    let id = room.doc("# One\n\nFirst.\n");
    room.round();
    for head in ["diary: on", "kind: other.plugin/board"] {
        room.writes("One.md", &format!("---\n{head}\n---\n# One\n\nTheirs.\n"));
        let told = acts(room.round());
        assert_ne!(told, [Act::Bring], "{head}");
        assert_eq!(room.body(id), "# One\n\nFirst.\n", "{head}");
    }
}

#[test]
fn a_book_nobody_can_read_moves_nothing() {
    let room = Room::new(OUT_ALONE);
    room.doc("# One\n\nFirst.\n");
    std::fs::write(room.home().join("book.json"), "{").unwrap();
    let ran = round(&Ground {
        session: &room.session,
        machine: MACHINE,
        standing: &|_| Some(every_way()),
        before: &|_, _| Ok(()),
        may: &opened,
        wrote: &|_| (),
        places: &|_, _, _| room.here(),
        lets: &|_, _, _, _| Ok(()),
    });
    assert!(matches!(ran, Ran::Stuck(Stuck::Unread)), "{ran:?}");
    assert_eq!(room.says("One.md"), None);
}

#[test]
fn what_goes_before_a_round_may_change_the_book_and_stops_it_when_it_fails() {
    let room = Room::new(OUT_ALONE);
    room.doc("# One\n\nFirst.\n");
    let ran = |before: &dyn Fn(&Aside, &Path) -> Result<(), Unready>| {
        round(&Ground {
            session: &room.session,
            machine: MACHINE,
            standing: &|_| Some(every_way()),
            before,
            may: &opened,
            wrote: &|_| (),
            places: &|_, _, _| room.here(),
            lets: &|_, _, _, _| Ok(()),
        })
    };
    let failed = ran(&|_, _| Err(Unready));
    assert!(matches!(failed, Ran::Stuck(Stuck::Before)), "{failed:?}");
    assert_eq!(room.says("One.md"), None);

    let name = held(&room.session).state.mirrors().next().unwrap().name();
    let all = |mirror: &String| Pause {
        mirror: mirror.clone(),
        doc: None,
        place: None,
    };
    let stopped = ran(&|seen, home| {
        assert_eq!(seen.state().mirrors().count(), 1);
        let _ = Book::change(home, MACHINE, |book| book.pause(all(&name), true));
        Ok(())
    });
    let Ran::Done(told) = stopped else {
        panic!("{stopped:?}")
    };
    assert_eq!(acts(told), [Act::Wait(Why::Paused)]);
    assert_eq!(room.says("One.md"), None);
}

#[test]
fn a_round_tells_whether_the_book_is_another() {
    let room = Room::new(OUT_ALONE);
    room.doc("# One\n\nFirst.\n");
    assert!(room.round().noted);
    assert!(!room.round().noted);
}

// Started by the tests below in a process of its own: it ends right before the file it is told not to write.
#[test]
#[ignore = "run by another test"]
fn a_round_of_another_process() {
    let at = PathBuf::from(std::env::var(HOUSE).unwrap());
    let before: usize = std::env::var(WRITES).unwrap().parse().unwrap();
    let room = Room::at(&at, OUT_ALONE);
    let looks = Cell::new(0);
    let stops = |_: &Installed, _: &str, _: Ways| {
        looks.set(looks.get() + 1);
        if looks.get() == before + 2 {
            println!("\nHALFWAY");
            let mut line = String::new();
            let _ = std::io::stdin().read_line(&mut line);
            std::process::abort();
        }
        room.here()
    };
    room.round_with(&|_| Some(every_way()), &stops);
}

#[test]
fn two_at_once_never_go_and_one_that_ends_halfway_is_picked_up() {
    use std::io::{BufRead, BufReader, Write};
    let room = Room::new(OUT_ALONE);
    for name in ["One", "Two", "Three"] {
        room.doc(&format!("# {name}\n\nFirst.\n"));
    }
    let mut other = Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--nocapture", "a_round_of_another_process"])
        .env(HOUSE, &room.at)
        .env(WRITES, "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let said = BufReader::new(other.stdout.take().unwrap());
    assert!(said.lines().any(|line| line.unwrap() == "HALFWAY"));
    let written = || std::fs::read_dir(room.place()).unwrap().count();
    assert_eq!(written(), 1);

    let ran = round(&Ground {
        session: &room.session,
        machine: MACHINE,
        standing: &|_| Some(every_way()),
        before: &|_, _| Ok(()),
        may: &opened,
        wrote: &|_| (),
        places: &|_, _, _| room.here(),
        lets: &|_, _, _, _| Ok(()),
    });
    assert!(matches!(ran, Ran::Busy), "{ran:?}");
    assert_eq!(written(), 1);

    other.stdin.take().unwrap().write_all(b"\n").unwrap();
    other.wait().unwrap();
    room.round();
    assert_eq!(written(), 3);
    assert_eq!(room.acts(), [Act::Rest, Act::Rest, Act::Rest]);
}
