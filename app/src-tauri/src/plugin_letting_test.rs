use std::collections::BTreeMap;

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
