//! What was deleted outside Tisty: the person says whether it is written again.

use super::*;

/// One that went to each of those files already.
fn went(to: &[(&str, &str)], words: &str, more: Value) -> Bed {
    let mut bed = bed(holding(EVERY), READS, words, to, more);
    while !bed.told().is_empty() {
        bed.agrees();
    }
    let record = bed.record.clone();
    bed.room.rounds(&record);
    bed
}

impl Bed {
    fn deletes(&self, file: &str) {
        std::fs::remove_file(self.file(file)).unwrap();
    }

    fn leaves(&self, leaves: &Leaves, paused: bool) -> bool {
        let what = serde_json::from_value(json!(leaves)).unwrap();
        in_settings::says_so(&self.room.session, &self.record, what, paused).unwrap()
    }

    /// As Settings tells it: how many of its files wait, and how many parts of it are paused.
    fn kept(&self) -> (usize, usize) {
        let wanted = |_: &Looked| vec![self.record.clone()];
        let told = in_settings::told_of(&self.room.session, &self.record, wanted).unwrap();
        (told[0].reviews.len(), told[0].parts.len())
    }
}

#[test]
fn a_deleted_file_is_written_again_with_a_yes() {
    let mut bed = went(TWO, TRIP, json!({}));
    bed.deletes("copy/all/Trip.md");
    let record = bed.record.clone();
    bed.room.rounds(&record);
    assert_eq!(bed.read("copy/all/Trip.md"), None, "never by itself");

    let cards = bed.cards();
    let mut ends = cards[0].ends.iter();
    let end = ends.find(|one| one.state == MirrorState::Missing).unwrap();
    assert_eq!((end.why, end.asks), (MirrorWhy::Gone, Some(MirrorWay::Out)));
    assert_eq!(bed.told()[0].asks, Asks::Again);
    let shown = bed.shown();
    assert_eq!(end.review.as_ref(), Some(&shown.review));
    assert_eq!((shown.asks, shown.new), (Asks::Out, true));
    assert_eq!(
        (shown.whys.as_slice(), shown.files.len()),
        (&["gone"][..], 1)
    );
    assert!(shown.yes.may);

    bed.agrees();
    assert_eq!(bed.read("copy/all/Trip.md").as_deref(), Some(TRIP));
    assert_eq!(bed.told(), []);
}

#[test]
fn each_place_it_was_deleted_from_is_asked_about_apart() {
    let to = json!([
        { "place": "notes", "at": "Trip.md" }, { "place": "notes", "at": "Too.md" },
        { "place": "copy", "at": "Trip.md" }, { "place": "copy", "at": "Too.md" },
    ]);
    let bed = went(TWO, TRIP, json!({ "to": to }));
    bed.deletes("notes/Trip.md");
    bed.deletes("copy/Trip.md");
    let told = bed.told();
    assert_eq!(told.len(), 2);
    let leaves = |one: &ClashTold| {
        let shown = bed.on(|table| table.yes_shown(&one.review, false));
        shown.unwrap().leaves.unwrap()
    };
    assert_ne!(leaves(&told[0]), leaves(&told[1]));
}

#[test]
fn left_deleted_it_is_not_asked_again() {
    let bed = went(ONE, TRIP, json!({}));
    bed.deletes("notes/Trip.md");
    bed.room.book.keep(&bed.room.now().1.mirrors()).unwrap();
    assert_eq!(bed.kept(), (1, 0));
    let leaves = bed.shown().leaves.unwrap();
    assert!(bed.leaves(&leaves, true));
    assert_eq!(bed.kept(), (0, 1));
    assert_eq!(bed.read("notes/Trip.md"), None);
    assert!(bed.leaves(&leaves, false));
    assert_eq!(bed.kept(), (1, 0), "Settings takes it back");
}

#[test]
fn a_deleted_file_that_runs_shows_what_would_run() {
    let bed = went(ONE, "# Trip\n\nNow: !`date`\n", json!({}));
    bed.deletes("notes/Trip.md");
    let shown = bed.shown();
    assert_eq!(shown.whys, ["gone", "runs"]);
    assert_eq!(shown.runs[0].lines, ["Now: !`date`"]);
}

#[test]
fn a_folder_that_lost_all_it_had_asks_nothing() {
    let to = json!([{ "place": "notes", "at": "a.md" }, { "place": "notes", "at": "b.md" }]);
    let bed = went(ONE, TRIP, json!({ "to": to }));
    bed.deletes("notes/a.md");
    assert_eq!(bed.told().len(), 1);
    bed.deletes("notes/b.md");
    assert_eq!(bed.told(), []);
    let cards = bed.cards();
    for end in &cards[0].ends {
        assert_eq!((end.state, &end.review), (MirrorState::Missing, &None));
    }
}

#[test]
fn a_piece_taken_out_by_hand_is_put_back_with_a_yes() {
    let to = json!([{
        "place": "notes", "at": "Trip.md", "part": { "kind": "section", "at": "Tisty" },
    }]);
    let mut bed = went(ONE, "mine\n", json!({ "to": to }));
    let put = bed.read("notes/Trip.md").unwrap();
    assert!(put.contains("mine"));
    std::fs::write(bed.file("notes/Trip.md"), "# Else\n").unwrap();
    let shown = bed.shown();
    assert_eq!((shown.whys.as_slice(), shown.new), (&["gone"][..], false));
    bed.agrees();
    let now = bed.read("notes/Trip.md").unwrap();
    assert!(now.starts_with("# Else\n") && now.contains("mine"));
}

#[test]
fn a_changed_item_of_a_list_is_not_offered_again() {
    let to = json!([{
        "place": "notes", "at": "s.json", "part": { "kind": "item", "at": "list" },
    }]);
    let bed = went(ONE, "\"ours\"", json!({ "to": to }));
    let put = bed.read("notes/s.json").unwrap();
    assert!(put.contains("\"ours\""));
    let changed = put.replace("ours", "theirs");
    std::fs::write(bed.file("notes/s.json"), changed).unwrap();
    assert_eq!(bed.told(), []);
    let cards = bed.cards();
    let end = &cards[0].ends[0];
    assert_eq!((end.why, end.asks), (MirrorWhy::Gone, None));
}
