use serde_json::{Value, json};
use tisty_core::api::syncing::mirror::named as mirror_of;

use super::*;
use crate::held;
use crate::plugins::kept::mirrors::here::tests::{EVERY, Room, holding, of_docs};
use crate::plugins::kept::synced::whose;

pub(crate) struct Desk {
    pub room: Room,
    pub undoing: Undoing,
    at: PathBuf,
    docs: Vec<String>,
}

impl Desk {
    /// Each title in a file of its own, all of one mirror and already written.
    pub fn new(record: &Installed, titles: &[&str]) -> Self {
        let mut room = Room::new();
        let docs: Vec<String> = titles.iter().map(|title| room.doc(title)).collect();
        let at = room.folder("notes");
        room.gives("notes", &at, &["out", "in"]);
        let all: Vec<&str> = docs.iter().map(String::as_str).collect();
        let union = of_docs(&room, &all, "{title}.md", (true, false));
        room.keeps(record, union);
        room.rounds(record);
        Self {
            room,
            undoing: Undoing::default(),
            at,
            docs,
        }
    }

    pub fn asks(&self, record: &Installed, asked: Value) -> Result<Shown, Fault> {
        let asked: MirrorDrop = serde_json::from_value(asked).unwrap();
        let looks: Looks<'_> = &|look| {
            self.room.on(|on| look(on));
            true
        };
        let session = &*self.room.session;
        ask(
            session,
            &self.undoing,
            record,
            ("main", Who::Plugin),
            &asked,
            looks,
        )
    }

    pub fn agrees(&self, now: &Installed) -> Result<Settled, String> {
        let sheet = self.undoing.sheets().values().next().unwrap().clone();
        let looks: Looks<'_> = &|look| {
            self.room.on(|on| look(on));
            true
        };
        let still = || Some(now.clone());
        undone(&self.room.session, &sheet, &still, looks).map_err(|why| why.code.to_owned())
    }

    pub fn there(&self) -> Vec<bool> {
        let all = ["Trip", "Plan"].iter();
        all.map(|one| self.at.join(format!("{one}.md")).exists())
            .collect()
    }

    pub fn is_set(&self) -> bool {
        let (state, _) = self.room.now();
        state.mirrors().any(|one| one.union.is_some())
    }

    fn is_paused(&self, doc: &str) -> bool {
        let (state, _) = self.room.now();
        let id = state.docs.values().find(|one| one.file == doc).unwrap().id;
        let book = Looked::of(&self.room.session).book().unwrap();
        let name = mirror_of(&whose(&holding(EVERY)), "notes");
        book.paused(&name, &id.to_string(), "notes")
    }
}

fn why(told: Result<Shown, Fault>) -> String {
    format!("{:?}", told.unwrap_err())
}

#[test]
fn undone_with_nothing_more_its_files_stay_and_nobody_keeps_them() {
    let record = holding(EVERY);
    let desk = Desk::new(&record, &["Trip", "Plan"]);
    let shown = desk.asks(&record, json!({ "mirror": "notes" })).unwrap();
    assert!(shown.whole && !shown.removes && shown.some.is_empty());
    assert_eq!((shown.docs, shown.places.len()), (2, 1));
    assert!(desk.is_set(), "nothing moves before the yes");
    let told = desk.agrees(&record).unwrap();
    assert_eq!(told.answer, Outcome::Done);
    assert!(!desk.is_set());
    assert_eq!(desk.there(), [true, true]);
}

#[test]
fn undone_with_its_files_one_somebody_changed_stays_and_says_why() {
    let record = holding(EVERY);
    let desk = Desk::new(&record, &["Trip", "Plan"]);
    std::fs::write(desk.at.join("Plan.md"), "mine\n").unwrap();
    let shown = desk.asks(&record, json!({ "mirror": "notes", "remove": true }));
    let shown = shown.unwrap();
    assert!(shown.whole && shown.removes);
    assert_eq!((shown.goes, shown.some.len()), (1, 2));
    let stays: Vec<_> = (shown.some.iter())
        .filter(|one| one.stays.is_some())
        .map(|one| one.title.as_deref())
        .collect();
    assert_eq!(stays, [Some("Plan")]);
    assert_eq!(desk.there(), [true, true]);

    desk.agrees(&record).unwrap();
    assert_eq!(desk.there(), [false, true]);
    assert!(!desk.is_set() && !desk.is_paused(&desk.docs[0]));
}

#[test]
fn the_file_of_one_thing_goes_and_the_mirror_goes_on_for_the_rest() {
    let record = holding(EVERY);
    let mut desk = Desk::new(&record, &["Trip", "Plan"]);
    let trip = desk.docs[0].clone();
    let asked = json!({ "mirror": "notes", "of": { "doc": trip }, "remove": true });
    let shown = desk.asks(&record, asked).unwrap();
    assert_eq!(shown.of[0].title.as_deref(), Some("Trip"));
    assert!(!shown.whole && shown.goes == 1);
    desk.agrees(&record).unwrap();
    assert_eq!(desk.there(), [false, true]);
    assert!(desk.is_set() && desk.is_paused(&trip) && !desk.is_paused(&desk.docs[1]));

    desk.room.book = Looked::of(&desk.room.session).book().unwrap();
    desk.room.rounds(&record);
    assert_eq!(desk.there(), [false, true], "it is not written again");
}

fn several(docs: &[&str]) -> Value {
    let of: Vec<Value> = docs.iter().map(|doc| json!({ "doc": doc })).collect();
    json!({ "mirror": "notes", "of": of, "remove": true })
}

#[test]
fn the_files_of_several_things_go_with_one_yes_and_the_mirror_goes_on_for_the_rest() {
    let record = holding(EVERY);
    let desk = Desk::new(&record, &["Trip", "Plan", "Rest"]);
    let (trip, plan) = (desk.docs[0].as_str(), desk.docs[1].as_str());
    let shown = desk.asks(&record, several(&[trip, plan, trip])).unwrap();
    let mut titles: Vec<_> = (shown.of.iter())
        .map(|one| one.title.as_deref().unwrap())
        .collect();
    titles.sort_unstable();
    assert_eq!(titles, ["Plan", "Trip"], "one said twice counts once");
    assert_eq!((shown.whole, shown.goes, shown.some.len()), (false, 2, 2));
    assert_eq!(desk.there(), [true, true], "nothing moves before the yes");

    desk.agrees(&record).unwrap();
    assert_eq!(desk.there(), [false, false]);
    assert!(desk.at.join("Rest.md").exists() && desk.is_set());
    let paused: Vec<bool> = desk.docs.iter().map(|doc| desk.is_paused(doc)).collect();
    assert_eq!(paused, [true, true, false]);
}

#[test]
fn one_missing_among_several_refuses_them_all_and_nobody_is_asked() {
    let record = holding(EVERY);
    let mut desk = Desk::new(&record, &["Trip", "Plan"]);
    let shut = desk.room.doc("Shut");
    desk.room.locks(&shut);
    let missing = format!("{:?}", Fault::from(Refused::Missing));
    for one in ["nobody", shut.as_str()] {
        let asked = several(&[&desk.docs[0], one, &desk.docs[1]]);
        assert_eq!(why(desk.asks(&record, asked)), missing);
    }
    assert!(desk.undoing.sheets().is_empty());
    assert_eq!(desk.there(), [true, true]);
}

#[test]
fn none_among_several_is_not_the_whole_mirror() {
    let record = holding(EVERY);
    let desk = Desk::new(&record, &["Trip"]);
    let told = why(desk.asks(&record, several(&[])));
    assert_eq!(told, format!("{:?}", Fault::invalid("of")));
}

#[test]
fn one_of_several_that_cannot_go_leaves_them_all_as_they_were() {
    let record = holding(EVERY);
    let desk = Desk::new(&record, &["Trip", "Plan"]);
    let all: Vec<&str> = desk.docs.iter().map(String::as_str).collect();
    desk.asks(&record, several(&all)).unwrap();
    let sheet = desk.undoing.sheets().values().next().unwrap().clone();
    std::fs::write(desk.at.join("Plan.md"), "mine\n").unwrap();
    assert_eq!(
        takes(&desk, &record, &sheet),
        Err("undoneChanged".to_owned())
    );
    assert_eq!(desk.there(), [true, true]);
    assert!(all.iter().all(|doc| !desk.is_paused(doc)));
}

#[test]
fn a_plugin_that_may_not_read_there_does_not_learn_that_one_of_several_changed() {
    let record = holding(EVERY);
    let desk = Desk::new(&record, &["Trip", "Plan"]);
    desk.room.gives("notes", &desk.at, &["out"]);
    std::fs::write(desk.at.join("Plan.md"), "mine\n").unwrap();
    let asked = several(&[&desk.docs[0], &desk.docs[1]]);
    let shown = desk.asks(&record, asked).unwrap();
    assert_eq!((shown.halts, shown.goes, shown.stays), (true, 0, 1));
    assert_eq!(shown.some.len(), 1);
    assert!(desk.undoing.sheets().is_empty(), "there is no yes to give");
}

#[test]
fn one_of_several_whose_file_is_gone_already_stops_no_other() {
    let record = holding(EVERY);
    let mut desk = Desk::new(&record, &["Trip"]);
    let rest = desk.room.doc("Rest");
    std::fs::remove_file(desk.at.join("Trip.md")).unwrap();
    let asked = several(&[&desk.docs[0], &rest]);
    let shown = desk.asks(&record, asked).unwrap();
    assert_eq!((shown.halts, shown.goes, shown.stays), (false, 0, 0));
    desk.agrees(&record).unwrap();
    assert!(desk.is_set() && desk.is_paused(&desk.docs[0]));
}

/// As a write cut halfway leaves it: the book has yet to know its file, and nobody can read it now.
fn cut_short(desk: &Desk, file: &str) {
    let at = desk.at.join(file);
    let kept = Looked::of(&desk.room.session).home().join("book.json");
    let mut book: Value = serde_json::from_slice(&std::fs::read(&kept).unwrap()).unwrap();
    let rows = book["rows"].as_object_mut().unwrap();
    let is_it = |row: &Value| row["at"].as_str().is_some_and(|at| at.ends_with(file));
    let key = rows.iter().find(|(_, row)| is_it(row)).unwrap().0.clone();
    let row = rows.remove(&key).unwrap();
    let begun = json!({ "at": at, "key": key, "row": row, "file": "unknown" });
    book["begun"] = json!({ key: begun });
    std::fs::write(&kept, serde_json::to_vec(&book).unwrap()).unwrap();
    std::fs::remove_file(&at).unwrap();
    std::fs::create_dir(&at).unwrap();
}

#[test]
fn several_with_one_that_cannot_go_are_refused_before_anybody_is_asked() {
    let changed = |desk: &Desk| std::fs::write(desk.at.join("Plan.md"), "mine\n").unwrap();
    let cut = |desk: &Desk| cut_short(desk, "Plan.md");
    let ways: [&dyn Fn(&Desk); 2] = [&changed, &cut];
    for stays in ways {
        let record = holding(EVERY);
        let desk = Desk::new(&record, &["Trip", "Plan"]);
        stays(&desk);
        let told = desk.asks(&record, several(&[&desk.docs[0], &desk.docs[1]]));
        assert_eq!(why(told), format!("{:?}", Fault::from(Refused::Unfit)));
        assert!(desk.undoing.sheets().is_empty());
        assert_eq!(desk.there(), [true, true]);
        assert!(desk.docs.iter().all(|doc| !desk.is_paused(doc)));
    }
}

#[test]
fn a_file_with_a_write_cut_before_is_said_to_stay_and_the_others_go() {
    let record = holding(EVERY);
    let desk = Desk::new(&record, &["Trip", "Plan"]);
    cut_short(&desk, "Plan.md");
    let shown = desk.asks(&record, json!({ "mirror": "notes", "remove": true }));
    let shown = shown.unwrap();
    assert_eq!((shown.goes, shown.stays), (1, 1));
    let stays = shown.some.iter().find(|one| one.stays.is_some()).unwrap();
    let lang = Looked::of(&desk.room.session).lang;
    assert_eq!(stays.title.as_deref(), Some("Plan"));
    assert_eq!(stays.stays, Some(says(lang, "leftHalfway")));

    desk.agrees(&record).unwrap();
    assert_eq!(desk.there(), [false, true]);
}

#[test]
fn the_files_of_one_place_go_and_the_mirror_stays_paused_there() {
    let record = holding(EVERY);
    let desk = Desk::new(&record, &["Trip"]);
    let asked = json!({ "mirror": "notes", "place": "notes", "remove": true });
    assert_eq!(desk.asks(&record, asked).unwrap().goes, 1);
    desk.agrees(&record).unwrap();
    assert_eq!(desk.there(), [false, false]);
    assert!(desk.is_set() && desk.is_paused(&desk.docs[0]));
}

#[test]
fn what_it_may_not_see_is_answered_as_what_is_not_there() {
    let record = holding(EVERY);
    let mut desk = Desk::new(&record, &["Trip"]);
    let mut other = record.clone();
    other.id = "two.example".into();
    let none = why(desk.asks(&record, json!({ "mirror": "nothing" })));
    assert_eq!(none, why(desk.asks(&other, json!({ "mirror": "notes" }))));
    assert_eq!(none, format!("{:?}", Fault::from(Refused::Missing)));

    let shut = desk.room.doc("Shut");
    desk.room.locks(&shut);
    let of = |doc: &str| json!({ "mirror": "notes", "of": { "doc": doc }, "remove": true });
    assert_eq!(why(desk.asks(&record, of(&shut))), none);
    assert_eq!(why(desk.asks(&record, of("nobody"))), none);
    let place = json!({ "mirror": "notes", "place": "other", "remove": true });
    assert_eq!(why(desk.asks(&record, place)), none);
    assert!(
        desk.undoing.sheets().is_empty(),
        "the person is asked of none"
    );
}

#[test]
fn a_place_alone_is_only_for_taking_files_away_and_never_undoes_it_all() {
    let record = holding(EVERY);
    let desk = Desk::new(&record, &["Trip"]);
    let invalid = format!("{:?}", Fault::invalid("remove"));
    for part in [
        json!({ "mirror": "notes", "place": "notes" }),
        json!({ "mirror": "notes", "place": "notes", "remove": false }),
    ] {
        assert_eq!(why(desk.asks(&record, part)), invalid);
    }
}

#[test]
fn the_files_of_one_that_only_brings_are_not_its_to_take_away() {
    let record = holding(EVERY);
    let mut desk = Desk::new(&record, &["Trip"]);
    let union = of_docs(&desk.room, &[&desk.docs[0]], "{title}.md", (false, true));
    desk.room.keeps(&record, union);
    let told = desk.asks(&record, json!({ "mirror": "notes", "remove": true }));
    assert_eq!(why(told), format!("{:?}", Fault::from(Refused::Unfit)));
}

#[test]
fn a_file_in_a_folder_it_may_no_longer_write_in_stays() {
    let record = holding(EVERY);
    let desk = Desk::new(&record, &["Trip"]);
    let at = desk.at.clone();
    desk.room.gives("notes", &at, &["in"]);
    let shown = desk.asks(&record, json!({ "mirror": "notes", "remove": true }));
    let shown = shown.unwrap();
    assert_eq!(shown.goes, 0);
    let lang = Looked::of(&desk.room.session).lang;
    assert_eq!(shown.some[0].stays, Some(says(lang, "notGiven")));
    desk.agrees(&record).unwrap();
    assert_eq!(desk.there(), [true, false]);
}

#[test]
fn a_yes_to_what_is_no_longer_so_touches_nothing() {
    let record = holding(EVERY);
    let desk = Desk::new(&record, &["Trip", "Plan"]);
    let all = json!({ "mirror": "notes", "remove": true });
    desk.asks(&record, all.clone()).unwrap();
    std::fs::write(desk.at.join("Plan.md"), "mine\n").unwrap();
    assert_eq!(desk.agrees(&record), Err("undoneChanged".to_owned()));
    assert!(desk.is_set() && desk.there() == [true, true]);

    desk.asks(&record, all).unwrap();
    let mut less = record.clone();
    less.granted.clear();
    assert_eq!(desk.agrees(&less), Err("stopped".to_owned()));
    assert!(desk.is_set() && desk.there() == [true, true]);

    std::fs::write(desk.at.join("Trip.md"), "mine\n").unwrap();
    assert_eq!(desk.agrees(&less), Err("undoneChanged".to_owned()));
    assert!(desk.is_set() && desk.there() == [true, true]);
}

#[test]
fn every_file_that_goes_is_shown_first_and_only_those_that_stay_are_cut_short() {
    let record = holding(EVERY);
    let desk = Desk::new(&record, &["Trip"]);
    let looked = Looked::of(&desk.room.session);
    let stood = |at: usize, act: Act| Stood {
        doc: String::new(),
        at: desk.at.join(format!("{at}.md")),
        part: None,
        act,
    };
    let stays = (0..MOST_STAY + 3).map(|at| stood(at, Act::Wait(Why::Behind)));
    let goes = (0..MOST_STAY + 5).map(|at| stood(1_000 + at, Act::Leave));
    let plan = Plan {
        reads: true,
        print: String::new(),
        docs: 0,
        places: Vec::new(),
        parts: Vec::new(),
        roots: BTreeMap::new(),
        stood: stays.chain(goes).collect(),
        taken: BTreeMap::new(),
    };
    let what = What {
        key: "notes".into(),
        remove: true,
        docs: BTreeSet::new(),
        place: None,
    };
    let shown = told(&looked, String::new(), (&what, &plan), false);
    assert_eq!((shown.goes, shown.more), (MOST_STAY + 5, 3));
    let (goes, stays) = shown.some.split_at(shown.goes);
    assert!(goes.iter().all(|one| one.stays.is_none()));
    assert!(stays.len() == MOST_STAY && stays.iter().all(|one| one.stays.is_some()));
}

fn takes(desk: &Desk, record: &Installed, sheet: &Sheet) -> Result<(), String> {
    let looked = Looked::of(&desk.room.session);
    let told = desk.room.on(|on| taken(&looked, on, record, sheet));
    told.map_err(|why| why.code.to_owned())
}

#[test]
fn a_file_written_after_the_person_looked_stays_and_so_does_the_mirror() {
    let record = holding(EVERY);
    let desk = Desk::new(&record, &["Trip", "Plan"]);
    desk.asks(&record, json!({ "mirror": "notes", "remove": true }))
        .unwrap();
    let mut sheet = desk.undoing.sheets().values().next().unwrap().clone();
    sheet.plan.stood.retain(|one| one.at.ends_with("Trip.md"));
    assert_eq!(takes(&desk, &record, &sheet), Err("undoneHalf".to_owned()));
    assert_eq!(desk.there(), [false, true]);
    assert!(desk.is_set() && desk.is_paused(&desk.docs[1]));
    let by_person = || {
        let book = Looked::of(&desk.room.session).book().unwrap();
        let of = mirror_of(&whose(&record), "notes");
        book.pauses_of(&of).any(|(_, person)| person)
    };
    assert!(!by_person());

    desk.asks(&record, json!({ "mirror": "notes", "remove": true }))
        .unwrap();
    let mut sheet = desk.undoing.sheets().values().next().unwrap().clone();
    (sheet.who, sheet.plan.stood) = (Who::Person, Vec::new());
    assert_eq!(takes(&desk, &record, &sheet), Err("undoneHalf".to_owned()));
    assert!(by_person(), "its plugin does not let it go on");
}

#[test]
fn a_slower_question_from_before_does_not_take_the_place_of_the_last_one() {
    let record = holding(EVERY);
    let desk = Desk::new(&record, &["Trip", "Plan"]);
    let last = std::cell::RefCell::new(String::new());
    let asked: MirrorDrop = serde_json::from_value(json!({ "mirror": "notes" })).unwrap();
    let looks: Looks<'_> = &|look| {
        let shown = desk.asks(&record, json!({ "mirror": "notes" })).unwrap();
        last.replace(shown.sheet);
        desk.room.on(|on| look(on));
        true
    };
    let session = &*desk.room.session;
    ask(
        session,
        &desk.undoing,
        &record,
        ("main", Who::Plugin),
        &asked,
        looks,
    )
    .unwrap();
    let kept = desk.undoing.sheets()[&record.id].ticket.clone();
    assert_eq!(kept, *last.borrow());
}

#[test]
fn one_not_given_any_more_halfway_brings_the_others_back_and_stops_nothing() {
    let record = holding(EVERY);
    let desk = Desk::new(&record, &["Trip", "Plan"]);
    let all = json!({ "mirror": "notes", "remove": true });
    let both = several(&[&desk.docs[0], &desk.docs[1]]);
    for asked in [all, both] {
        desk.asks(&record, asked).unwrap();
        halfway(&desk);
        assert_eq!(desk.there(), [true, true]);
        assert!(!desk.is_paused(&desk.docs[0]) && !desk.is_paused(&desk.docs[1]));
    }
}

fn halfway(desk: &Desk) {
    let plan = desk.undoing.sheets().values().next().unwrap().plan.clone();
    let looked = Looked::of(&desk.room.session);
    let asked = std::cell::Cell::new(0);
    // Each of the two is asked for once before any goes, and then again as its turn comes.
    let lets = |_: &Row| {
        asked.set(asked.get() + 1);
        match asked.get() {
            4 => Err(Why::Unagreed),
            _ => Ok(()),
        }
    };
    let here = (&*looked.home(), looked.machine().unwrap());
    let told = patiently(here, &plan.parts, &plan.roots, &lets, &|_| true);
    assert_eq!(refused(told.unwrap_err()).code, "undoneChanged");
}

#[test]
fn one_that_was_to_go_and_could_not_is_told_and_goes_the_next_time() {
    let record = holding(EVERY);
    let desk = Desk::new(&record, &["Trip", "Plan"]);
    let all = json!({ "mirror": "notes", "remove": true });
    desk.asks(&record, all.clone()).unwrap();
    let sheet = desk.undoing.sheets().values().next().unwrap().clone();
    let plan = desk.at.join("Plan.md");
    let was = std::fs::read(&plan).unwrap();
    std::fs::write(&plan, "mine\n").unwrap();
    assert_eq!(takes(&desk, &record, &sheet), Err("undoneHalf".to_owned()));
    assert_eq!(desk.there(), [false, true]);

    std::fs::write(&plan, was).unwrap();
    assert_eq!(desk.asks(&record, all).unwrap().goes, 1);
    desk.agrees(&record).unwrap();
    assert!(!desk.is_set() && desk.there() == [false, false]);
}

#[test]
fn a_piece_is_shown_as_one_and_still_says_that_a_program_obeys_its_file() {
    let obeyed: Vec<&str> = EVERY.iter().copied().chain(["mirror.obeyed"]).collect();
    let record = holding(&obeyed);
    let mut desk = Desk::new(&record, &["Trip"]);
    let at = desk.at.clone();
    let uses = &["out", "in", "obeyed"];
    desk.room.gives("notes", &at, uses);
    std::fs::write(at.join("Notes.md"), "# Mine\n\nkept\n").unwrap();
    let doc = desk.room.writes("By train.\n");
    let mut union = of_docs(&desk.room, &[&doc], "Notes.md", (true, false));
    union["to"][0]["part"] = json!({ "kind": "section", "at": "Plan" });
    desk.room.keeps(&record, union);
    desk.room.rounds(&record);
    let shown = desk.asks(&record, json!({ "mirror": "notes", "remove": true }));
    let shown = shown.unwrap();
    let piece = shown.some.iter().find(|one| one.part.is_some());
    let piece = piece.unwrap();
    assert_eq!((shown.pieces, piece.stays.as_deref()), (1, None));
    assert_eq!(piece.taken, Some(PlaceUse::Obeyed));
}

#[test]
fn one_whose_file_is_already_gone_keeps_nothing_from_being_undone() {
    let record = holding(EVERY);
    let desk = Desk::new(&record, &["Trip", "Plan"]);
    std::fs::remove_file(desk.at.join("Plan.md")).unwrap();
    let shown = desk.asks(&record, json!({ "mirror": "notes", "remove": true }));
    let shown = shown.unwrap();
    assert_eq!((shown.goes, shown.some.len()), (1, 1));
    desk.agrees(&record).unwrap();
    assert!(!desk.is_set() && desk.there() == [false, false]);
}

#[test]
fn a_piece_that_goes_leaves_its_file_as_it_was_before_it() {
    let record = holding(EVERY);
    let mut desk = Desk::new(&record, &["Trip"]);
    let file = desk.at.join("list.md");
    let was = "# Mine\r\n\r\nkept\r\n";
    std::fs::write(&file, was).unwrap();
    let doc = desk.room.writes("Say hello.\n");
    let mut union = of_docs(&desk.room, &[&doc], "list.md", (true, false));
    union["to"][0]["part"] = json!({ "kind": "section", "at": "Plan" });
    desk.room.keeps(&record, union);
    desk.room.rounds(&record);
    assert_ne!(std::fs::read_to_string(&file).unwrap(), was);
    let shown = desk.asks(&record, json!({ "mirror": "notes", "remove": true }));
    assert_eq!(shown.unwrap().pieces, 1);
    desk.agrees(&record).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), was);
}

#[test]
fn what_a_plugin_keeps_is_called_by_its_name_when_its_file_goes() {
    let record = holding(&[EVERY, &["store.own"]].concat());
    let mut desk = Desk::new(&record, &["Trip"]);
    let private = held(&desk.room.session).paths.private();
    let set = crate::plugins::kept::own::Asked::set("entry", json!("words\n")).unwrap();
    crate::plugins::kept::own::answered(&private, &record.id, set).unwrap();
    let mut union = of_docs(&desk.room, &[], "{title}.txt", (true, false));
    union["of"] = json!({});
    union["own"] = json!(["entry"]);
    desk.room.keeps(&record, union);
    let laid = desk.room.asks(&record, |ground| {
        let (state, _) = desk.room.now();
        ground.laid(
            &state,
            &held(&desk.room.session).config.device_id,
            &desk.room.book,
        )
    });
    let yes = tisty_core::api::syncing::mirror::Answer {
        keep: tisty_core::api::syncing::mirror::Side::Doc,
        here: tisty_core::api::syncing::linked::printed(b"words\n"),
        there: None,
        anew: false,
    };
    desk.room.book.answer(laid.due[0].thing().spot(), yes);
    desk.room.rounds(&record);
    assert!(desk.at.join("entry.txt").exists());
    let shown = desk.asks(&record, json!({ "mirror": "notes", "remove": true }));
    let shown = shown.unwrap();
    let entry = shown.some.iter().find(|one| one.at.ends_with("entry.txt"));
    assert_eq!(entry.unwrap().title.as_deref(), Some("entry"));
}

#[test]
fn one_thing_leaves_a_mirror_with_its_file_as_it_is_and_the_rest_goes_on() {
    // It takes no file away, so it needs no leave for that.
    let record = holding(&["mirror.in", "docs.read"]);
    let mut desk = Desk::new(&holding(EVERY), &["Trip", "Plan"]);
    let (trip, other) = (desk.docs[0].clone(), desk.room.doc("Other"));
    let of = |doc: &str| json!({ "mirror": "notes", "of": { "doc": doc } });
    let missing = format!("{:?}", Fault::from(Refused::Missing));
    assert_eq!(why(desk.asks(&record, of(&other))), missing);

    let shown = desk.asks(&record, of(&trip)).unwrap();
    assert!(!shown.whole && !shown.removes && shown.some.is_empty());
    assert_eq!((shown.of.len(), shown.places.len()), (1, 1));
    assert!(!desk.is_paused(&trip), "nothing moves before the yes");
    desk.agrees(&record).unwrap();
    assert!(desk.is_set() && desk.is_paused(&trip) && !desk.is_paused(&desk.docs[1]));
    assert_eq!(desk.there(), [true, true]);
    let (state, _) = desk.room.now();
    assert_eq!(state.released().out.len(), 1);

    std::fs::write(desk.at.join("Trip.md"), "mine\n").unwrap();
    desk.room.types(&trip, "# Trip\n\nMore.\n");
    desk.room.types(&desk.docs[1], "# Plan\n\nMore.\n");
    desk.room.book = Looked::of(&desk.room.session).book().unwrap();
    desk.room.rounds(&holding(EVERY));
    let said = |name: &str| std::fs::read_to_string(desk.at.join(name)).unwrap();
    assert_eq!(said("Trip.md"), "mine\n");
    assert_eq!(said("Plan.md"), "# Plan\n\nMore.\n");
}

#[test]
fn one_thing_leaves_a_mirror_that_nobody_agreed_to_on_this_computer() {
    let record = holding(EVERY);
    let mut desk = Desk::new(&record, &["Trip"]);
    let other = desk.room.doc("Other");
    let union = of_docs(&desk.room, &[&desk.docs[0]], "{title}.md", (true, true));
    let union = serde_json::from_value(union).unwrap();
    let mut now = held(&desk.room.session);
    let (by, at) = (now.config.device_id.clone(), jiff::Timestamp::now());
    let all = vec![("other".to_owned(), Some(union))];
    let ops = now.state.mirroring(&by, at, &whose(&record), all);
    now.commit_all(ops.unwrap()).unwrap();
    drop(now);

    let of = |doc: &str| json!({ "mirror": "other", "of": { "doc": doc } });
    let missing = format!("{:?}", Fault::from(Refused::Missing));
    assert_eq!(why(desk.asks(&record, of(&other))), missing);
    desk.asks(&record, of(&desk.docs[0])).unwrap();
    desk.agrees(&record).unwrap();
    assert!(!desk.is_paused(&desk.docs[0]), "the other one goes on");
    let out = desk.room.now().0.released().out;
    let of = mirror_of(&whose(&record), "other");
    assert!(out.len() == 1 && out.iter().all(|one| one.mirror == of));
}
