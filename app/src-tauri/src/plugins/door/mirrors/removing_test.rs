use serde_json::{Value, json};
use tisty_plugin::calls::things::Outcome;

use super::*;
use crate::plugins::asking::mirrors::undoing::tests::Desk;
use crate::plugins::kept::mirrors::here::tests::{EVERY, holding};

fn asks(desk: &Desk, removing: &Removing, record: &Installed, asked: Value) -> Answer<Removal> {
    let asked: MirrorDrop = serde_json::from_value(asked).unwrap();
    let looks: Looks<'_> = &|look| {
        desk.room.on(|on| look(on));
        true
    };
    ask(&desk.room.session, removing, record, "main", &asked, looks)
}

#[test]
fn the_person_and_the_plugin_are_asked_apart_and_the_files_go_only_when_the_person_says_so() {
    let record = holding(EVERY);
    let mut desk = Desk::new(&record, &["Trip", "Plan"]);
    let theirs = desk.asks(&record, json!({ "mirror": "notes" })).unwrap();

    let removing = Removing::default();
    let first = asks(&desk, &removing, &record, json!({ "mirror": "notes" })).unwrap();
    assert!(first.may_take && !first.shown.removes);
    let both = json!({ "mirror": "notes", "remove": true });
    let shown = asks(&desk, &removing, &record, both).unwrap().shown;
    assert_eq!((shown.removes, shown.goes), (true, 2));
    assert_ne!(shown.sheet, theirs.sheet);
    assert!(desk.is_set() && desk.there() == [true, true]);

    let of_the_plugin = std::mem::replace(&mut desk.undoing, removing.0);
    assert_eq!(desk.agrees(&record).unwrap().answer, Outcome::Done);
    assert!(!desk.is_set());
    assert_eq!(desk.there(), [false, false]);

    desk.undoing = of_the_plugin;
    assert_eq!(desk.agrees(&record).unwrap_err(), "undoneChanged");
}

#[test]
fn one_whose_plugin_may_write_no_more_is_removed_and_its_files_stay() {
    let mut desk = Desk::new(&holding(EVERY), &["Trip", "Plan"]);
    let less = holding(&["mirror.in", "docs.read"]);
    let removing = Removing::default();
    let told = asks(&desk, &removing, &less, json!({ "mirror": "notes" })).unwrap();
    assert!(!told.may_take);
    desk.undoing = removing.0;
    desk.agrees(&less).unwrap();
    assert!(!desk.is_set());
    assert_eq!(desk.there(), [true, true]);
}

#[test]
fn one_that_is_gone_already_is_said_to_be() {
    let record = holding(EVERY);
    let desk = Desk::new(&record, &["Trip", "Plan"]);
    let removing = Removing::default();
    let told = asks(&desk, &removing, &record, json!({ "mirror": "other" }));
    assert_eq!(told.unwrap_err().code, "gone");
}
