use serde_json::{Value, json};
use tisty_core::api::syncing::mirror::named as mirror_of;
use tisty_plugin::record::Installed;

use super::*;
use crate::plugins::kept::mirrors::here::tests::{EVERY, Room, holding, of_docs};
use crate::plugins::kept::synced::whose;

struct Desk {
    room: Room,
    at: PathBuf,
    docs: Vec<String>,
}

impl Desk {
    fn new(record: &Installed, titles: &[&str]) -> Self {
        let mut room = Room::new();
        let docs: Vec<String> = titles.iter().map(|title| room.doc(title)).collect();
        let at = room.folder("notes");
        room.gives("notes", &at, &["out", "in"]);
        let all: Vec<&str> = docs.iter().map(String::as_str).collect();
        room.keeps(record, of_docs(&room, &all, "{title}.md", (true, false)));
        room.rounds(record);
        Self { room, at, docs }
    }

    fn looked(&self) -> Looked {
        Looked::of(&self.room.session)
    }

    fn ids(&self, files: &[&String]) -> BTreeSet<DocId> {
        let (state, _) = self.room.now();
        let its = state.docs.values().filter(|one| files.contains(&&one.file));
        its.map(|one| one.id).collect()
    }

    fn foreseen(&self, record: &Installed, docs: &BTreeSet<DocId>) -> Leaving {
        let looks: Looks<'_> = &|look| {
            self.room.on(|on| look(on));
            true
        };
        foreseen(&self.looked(), record, docs, looks).unwrap()
    }

    fn takes(
        &self,
        record: &Installed,
        leaving: &Leaving,
        shown: &dyn Fn(&Stood) -> bool,
    ) -> Vec<Act> {
        let looks: Looks<'_> = &|look| {
            self.room.on(|on| look(on));
            true
        };
        let stayed = gone(&self.looked(), record, leaving, shown, looks).unwrap();
        stayed.iter().map(|one| one.act).collect()
    }

    fn there(&self, title: &str) -> bool {
        self.at.join(format!("{title}.md")).exists()
    }

    fn book(&self) -> Book {
        self.looked().book().unwrap()
    }

    fn pauses(&self, record: &Installed) -> usize {
        let name = mirror_of(&whose(record), "notes");
        self.book().pauses_of(&name).count()
    }
}

fn named_in<'a>(all: impl Iterator<Item = (&'a Stood, &'a str)>) -> Vec<(String, String)> {
    all.map(|(one, place)| {
        let name = one.at.file_name().unwrap().to_string_lossy();
        (name.into_owned(), place.to_owned())
    })
    .collect()
}

fn in_notes(name: &str) -> Vec<(String, String)> {
    vec![(name.to_owned(), "notes".to_owned())]
}

#[test]
fn a_document_deleted_takes_its_file_with_a_copy_and_no_other() {
    let record = holding(EVERY);
    let desk = Desk::new(&record, &["Trip", "Plan"]);
    let docs = desk.ids(&[&desk.docs[0]]);
    let leaving = desk.foreseen(&record, &docs);
    assert_eq!(named_in(leaving.goes()), in_notes("Trip.md"));
    assert!(desk.there("Trip"), "nothing goes before the answer");

    desk.room.drops(&desk.docs[0]);
    assert!(desk.takes(&record, &leaving, &|_| true).is_empty());
    assert!(!desk.there("Trip") && desk.there("Plan"));
    let kept = tisty_core::api::syncing::linked::kept(
        &desk.looked().home(),
        &leaving.goes().next().unwrap().0.at,
    );
    assert!(!kept.is_empty());
}

#[test]
fn one_somebody_changed_or_that_was_not_shown_stays() {
    let record = holding(EVERY);
    let desk = Desk::new(&record, &["Trip", "Plan"]);
    std::fs::write(desk.at.join("Plan.md"), "mine\n").unwrap();
    let docs = desk.ids(&[&desk.docs[0], &desk.docs[1]]);
    let leaving = desk.foreseen(&record, &docs);
    assert_eq!(named_in(leaving.goes()), in_notes("Trip.md"));
    assert_eq!(named_in(leaving.changed()), in_notes("Plan.md"));

    desk.takes(&record, &leaving, &|_| false);
    assert!(desk.there("Trip") && desk.there("Plan"));
    desk.takes(&record, &leaving, &|_| true);
    assert!(!desk.there("Trip") && desk.there("Plan"));
}

#[test]
fn a_file_written_right_before_a_cut_is_named_with_its_place_and_goes() {
    let record = holding(EVERY);
    let desk = Desk::new(&record, &["Trip", "Plan"]);
    let kept = desk.looked().home().join("book.json");
    let mut book: Value = serde_json::from_slice(&std::fs::read(&kept).unwrap()).unwrap();
    let rows = book["rows"].as_object_mut().unwrap();
    let is_it = |row: &Value| row["at"].as_str().is_some_and(|at| at.ends_with("Trip.md"));
    let key = rows.iter().find(|(_, row)| is_it(row)).unwrap().0.clone();
    let row = rows.remove(&key).unwrap();
    let begun = json!({ "at": row["at"], "key": key, "file": row["file"], "row": row });
    book["begun"] = json!({ key: begun });
    std::fs::write(&kept, serde_json::to_vec(&book).unwrap()).unwrap();

    let leaving = desk.foreseen(&record, &desk.ids(&[&desk.docs[0]]));
    assert_eq!(named_in(leaving.goes()), in_notes("Trip.md"));
    desk.takes(&record, &leaving, &|_| true);
    assert!(!desk.there("Trip") && desk.there("Plan"));
}

#[test]
fn a_document_that_could_not_be_deleted_keeps_its_file() {
    let record = holding(EVERY);
    let desk = Desk::new(&record, &["Trip", "Plan"]);
    let docs = desk.ids(&[&desk.docs[0], &desk.docs[1]]);
    let stays = desk.ids(&[&desk.docs[1]]);
    let leaving = desk.foreseen(&record, &docs).but(&stays).for_good();
    assert_eq!(named_in(leaving.goes()), in_notes("Trip.md"));
    desk.room.drops(&desk.docs[0]);
    desk.takes(&record, &leaving, &|_| true);
    assert!(!desk.there("Trip") && desk.there("Plan"));
    assert_eq!(
        desk.pauses(&record),
        0,
        "one that comes back goes there again"
    );
}

#[test]
fn one_changed_after_the_question_is_not_taken_away() {
    let record = holding(EVERY);
    let desk = Desk::new(&record, &["Trip"]);
    let leaving = desk.foreseen(&record, &desk.ids(&[&desk.docs[0]]));
    std::fs::write(desk.at.join("Trip.md"), "mine\n").unwrap();
    let stayed = desk.takes(&record, &leaving, &|_| true);
    assert_eq!(stayed, [Act::Wait(Why::Behind)]);
    assert!(desk.there("Trip"));
}

#[test]
fn one_that_cannot_go_stops_no_other_and_is_not_written_again() {
    let record = holding(EVERY);
    let desk = Desk::new(&record, &["Trip", "Plan"]);
    let docs = desk.ids(&[&desk.docs[0], &desk.docs[1]]);
    let leaving = desk.foreseen(&record, &docs);
    let asked = std::cell::Cell::new(0);
    // Each is asked for once before it goes, and then again as its turn comes.
    let lets = |_: &Row| {
        asked.set(asked.get() + 1);
        match asked.get() {
            2 => Err(Why::Unagreed),
            _ => Ok(()),
        }
    };
    let looked = desk.looked();
    let here = (&*looked.home(), looked.machine().unwrap());
    let stayed = each(here, &leaving, &lets).unwrap();
    let [one] = stayed.as_slice() else {
        panic!("{stayed:?}");
    };
    assert_eq!(one.act, Act::Wait(Why::Failed));
    assert_ne!(desk.there("Trip"), desk.there("Plan"));
    assert_eq!(desk.pauses(&record), 2);
}

#[test]
fn a_place_paused_whole_is_named_and_loses_nothing() {
    let record = holding(EVERY);
    let desk = Desk::new(&record, &["Trip"]);
    let all = Pause {
        mirror: mirror_of(&whose(&record), "notes"),
        doc: None,
        place: Some("notes".into()),
    };
    let looked = desk.looked();
    Book::change(&looked.home(), looked.machine().unwrap(), |book| {
        book.pause_aside(all.clone(), true)
    })
    .unwrap();
    let leaving = desk.foreseen(&record, &desk.ids(&[&desk.docs[0]]));
    assert!(leaving.files.is_empty());
    assert_eq!(leaving.paused, BTreeSet::from(["notes".to_owned()]));
    desk.takes(&record, &leaving, &|_| true);
    assert!(desk.there("Trip"));
}

#[test]
fn taken_out_here_it_is_not_written_again_until_it_is_let_back_in() {
    let record = holding(EVERY);
    let mut desk = Desk::new(&record, &["Trip"]);
    let docs = desk.ids(&[&desk.docs[0]]);
    let leaving = desk.foreseen(&record, &docs);
    desk.takes(&record, &leaving, &|_| true);
    desk.room.book = desk.book();
    desk.room.rounds(&record);
    assert!(!desk.there("Trip") && desk.pauses(&record) == 1);

    back(&desk.looked(), &record, &docs).unwrap();
    assert_eq!(desk.pauses(&record), 0);
    desk.room.book = desk.book();
    desk.room.rounds(&record);
    assert!(desk.there("Trip"));
}

#[test]
fn what_the_person_paused_in_settings_stays_paused_when_it_is_let_back_in() {
    let record = holding(EVERY);
    let desk = Desk::new(&record, &["Trip"]);
    let docs = desk.ids(&[&desk.docs[0]]);
    let theirs = Pause {
        mirror: mirror_of(&whose(&record), "notes"),
        doc: Some(docs.first().unwrap().to_string()),
        place: None,
    };
    let looked = desk.looked();
    Book::change(&looked.home(), looked.machine().unwrap(), |book| {
        book.pause(theirs.clone(), true)
    })
    .unwrap();
    back(&desk.looked(), &record, &docs).unwrap();
    assert_eq!(desk.pauses(&record), 1);
}

#[test]
fn a_plugin_that_may_write_no_more_has_none_of_its_files_taken_away() {
    let record = holding(EVERY);
    let desk = Desk::new(&record, &["Trip"]);
    let docs = desk.ids(&[&desk.docs[0]]);
    let leaving = desk.foreseen(&holding(&["mirror.in", "docs.read"]), &docs);
    assert_eq!(leaving.goes().count(), 0);
}

#[test]
fn taking_one_file_away_by_itself_stops_nothing_else_of_its_document() {
    let record = holding(EVERY);
    let desk = Desk::new(&record, &["Trip", "Plan"]);
    let docs = desk.ids(&[&desk.docs[0], &desk.docs[1]]);
    let at = as_led(&desk.at.join("Trip.md"));
    let leaving = desk.foreseen(&record, &docs).of_file(&at).for_good();
    assert_eq!(named_in(leaving.goes()), in_notes("Trip.md"));

    desk.takes(&record, &leaving, &|_| true);

    assert!(!desk.there("Trip") && desk.there("Plan"));
    assert_eq!(desk.pauses(&record), 0);
}
