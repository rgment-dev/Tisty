use std::collections::BTreeMap;

use serde_json::json;
use tisty_plugin::bridge::METHODS;
use tisty_plugin::calls::{Ask, By, Lacks};
use tisty_plugin::trust::Provenance;

use super::*;

fn board() -> Installed {
    Installed {
        id: "weather-board".to_owned(),
        name: "Weather".to_owned(),
        version: "1.0.0".to_owned(),
        api: "1.0.0".to_owned(),
        print: "abc".to_owned(),
        provenance: Provenance::Reviewed,
        sealed_by: None,
        declared: Vec::new(),
        granted: Vec::new(),
        guides: BTreeMap::new(),
        linked: Vec::new(),
        stated: tisty_plugin::runs::Stated::default(),
    }
}

#[test]
fn only_a_plugin_that_talked_is_held_back() {
    let private = tempfile::tempdir().unwrap();
    assert_eq!(asks(private.path(), &board()), Ok(false));

    crate::plugin_talked::keep(private.path(), "another").unwrap();
    assert_eq!(asks(private.path(), &board()), Ok(false));
}

#[test]
fn one_that_talked_and_may_not_ask_sends_nothing() {
    let private = tempfile::tempdir().unwrap();
    crate::plugin_talked::keep(private.path(), "weather-board").unwrap();
    let lacks = Refused::Lacks(Lacks {
        by: By::Person,
        permission: CONFIRMED,
        ask: Ask::Never,
    });
    assert_eq!(asks(private.path(), &board()), Err(lacks));
}

#[test]
fn a_no_is_told_as_one() {
    assert_eq!(allowed::<()>(Answered::Declined).unwrap_err().why, NO);
}

// Each call says here whether it writes inside Tisty, so one that comes later is not let out unasked by an oversight.
const STAYS: &[&str] = &[
    "agents.keep",
    "agents.openImport",
    "agents.setMeterMark",
    "docs.addEntry",
    "docs.append",
    "docs.create",
    "docs.deleteEntry",
    "docs.moveEntry",
    "docs.unflag",
    "docs.update",
    "docs.updateEntry",
    "linked.ask",
    "notices.show",
    "store.delete",
    "store.set",
    "tasks.addNote",
    "tasks.create",
    "tree.show",
    "ui.setItems",
];

#[test]
fn every_call_that_does_more_than_read_says_whether_it_leaves_tisty() {
    let reads = |name: &str| {
        let does = name.split_once('.').map_or(name, |(_, does)| does);
        ["get", "list", "check", "search", "draw", "plan"]
            .iter()
            .any(|one| does.starts_with(one))
    };
    for (name, method) in METHODS {
        let leaves = goes_beyond(*method) || *method == Method::NetworkFetch;
        let told = [reads(name), STAYS.contains(name), leaves];
        let times = told.iter().filter(|one| **one).count();
        assert_eq!(times, 1, "{name}: {told:?}");
    }
}

#[test]
fn only_the_window_is_told_that_it_is_asked_elsewhere() {
    let looked = || json!({"ticket": "T"});
    assert_eq!(marked(looked(), false), looked());
    assert_eq!(
        marked(looked(), true),
        json!({"ticket": "T", "askedApart": true})
    );
}
