use std::collections::BTreeMap;

use serde_json::json;
use tisty_plugin::bridge::METHODS;
use tisty_plugin::calls::{Ask, By, Lacks};
use tisty_plugin::trust::Provenance;

use super::*;

// Which ones talked is known to the whole process, so each test has its own.
fn board(id: &str) -> Installed {
    Installed {
        id: id.to_owned(),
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
    assert_eq!(asks(private.path(), &board("it-never-talked")), Ok(false));

    crate::plugin_talked::keep(private.path(), "another-that-talked").unwrap();
    assert_eq!(asks(private.path(), &board("it-never-talked")), Ok(false));
}

#[test]
fn one_that_talked_and_may_not_ask_sends_nothing() {
    let private = tempfile::tempdir().unwrap();
    crate::plugin_talked::keep(private.path(), "it-may-not-ask").unwrap();
    let lacks = Refused::Lacks(Lacks {
        by: By::Person,
        permission: CONFIRMED,
        ask: Ask::Never,
    });
    assert_eq!(asks(private.path(), &board("it-may-not-ask")), Err(lacks));
}

#[test]
fn a_no_is_told_as_one() {
    assert_eq!(allowed::<()>(Answered::Declined).unwrap_err().why, NO);
}

// Each call says here whether it writes inside Tisty, so one that comes later is not let out unasked by an oversight.
const STAYS: &[&str] = &[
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

#[cfg(tisty_flag = "plugin_api_next")]
const NEXT_STAYS: &[&str] = &[
    "clock.set",
    "device.record",
    "docs.createFolder",
    "docs.move",
    "docs.setFields",
    "drafts.drop",
    "drafts.hold",
    "drafts.save",
    "files.add",
    "files.read",
    "history.compare",
    "history.get",
    "history.keep",
    "history.restore",
    "live.drop",
    "network.askSite",
    "places.ask",
    "reviews.drop",
    "reviews.open",
    "reviews.propose",
    "talks.check",
    "talks.close",
    "talks.fill",
    "talks.handOff",
    "talks.open",
    "talks.send",
    "talks.set",
    "talks.stop",
    "tasks.close",
    "tasks.update",
    "texts.openLink",
];

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn every_call_of_the_next_minor_says_whether_it_leaves_tisty_too() {
    use tisty_plugin::family::{Does, doors};
    let does_more = |does| matches!(does, Does::Writes | Does::Asks);
    let untold: Vec<_> = doors()
        .filter(|door| does_more(door.does))
        .map(|door| door.name)
        .filter(|name| NEXT_STAYS.contains(name) == next_goes_beyond(name))
        .collect();
    assert!(untold.is_empty(), "{untold:?}");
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

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn one_that_talked_makes_no_mirror_write_what_the_person_is_not_shown() {
    let board = board("it-keeps-a-mirror");
    for (name, shown) in [
        ("mirror.run", false),
        ("mirror.pause", false),
        ("mirror.set", true),
        ("mirror.drop", true),
    ] {
        assert!(next_goes_beyond(name), "{name}");
        assert_eq!(unseen_or_not(&board, name, true).is_ok(), shown, "{name}");
        assert_eq!(unseen_or_not(&board, name, false), Ok(()), "{name}");
    }
}
