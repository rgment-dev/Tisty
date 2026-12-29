use std::collections::BTreeMap;

use super::*;
use crate::package::Package;
use crate::permission::all;
use crate::trust::Provenance;
use crate::update::{Update, update};
use crate::{Admission, admit};

fn asks(id: &str, more: &str) -> String {
    format!(r#"{{"id":"{id}","why":"It needs it.","required":false{more}}}"#)
}

fn package(version: &str, api: &str, permissions: &[String]) -> Admission {
    let manifest = format!(
        r#"{{"id":"kanban-board","name":"Kanban","version":"{version}","api":"{api}","description":"A board.","author":{{"name":"Ana","url":"https://example.com"}},"repository":"https://example.com/kanban","license":"MIT","tisty":">=1.0.0","platforms":["windows","macos","linux"],"permissions":[{}],"contributes":{{}}}}"#,
        permissions.join(",")
    );
    let files = BTreeMap::from([
        ("manifest.json".to_owned(), manifest.into_bytes()),
        ("app.js".to_owned(), b"x".to_vec()),
    ]);
    admit(
        &Package::from_contents(files).unwrap(),
        Provenance::Reviewed,
    )
    .unwrap()
}

fn before(given: &[&str], refused: &[&str]) -> Installed {
    let all: Vec<String> = given.iter().chain(refused).map(|id| asks(id, "")).collect();
    let admission = package("1.0.0", "1.0.0", &all);
    let taken: Vec<Grant> = admission
        .optional()
        .map(Grant::of)
        .filter(|one| given.contains(&one.id.as_str()))
        .collect();
    crate::install::choose_each(&admission, &taken, &taken, &[]).unwrap()
}

/// What it holds after, and what is asked of the person.
fn after(was: &Installed, api: &str, permissions: &[String]) -> (Vec<String>, Vec<String>) {
    let ids = |all: &[Grant]| all.iter().map(|one| one.id.clone()).collect();
    match update(was, &package("2.0.0", api, permissions)).unwrap() {
        Update::Ready(record) => (ids(&record.granted), Vec::new()),
        Update::Paused(paused) => (ids(&paused.record.granted), ids(&paused.asks)),
    }
}

fn one(id: &str) -> Vec<String> {
    vec![id.to_owned()]
}

fn grant(id: &str, required: bool, reach: Reach) -> Grant {
    Grant {
        id: id.to_owned(),
        required,
        reach,
        within: None,
    }
}

fn to_next(was: &Installed, asked: &Grant) -> Answered {
    answered(was, &Version::new(1, 1, 0), asked)
}

#[test]
fn what_an_older_permission_gave_is_given_and_what_was_refused_stays_refused() {
    for covering in COVERINGS {
        for id in covering.now {
            let reach = match rule_of(id).unwrap().narrowing {
                Narrowing::Nothing => Reach::Everything,
                _ => Reach::Root(Root::Agents),
            };
            let asked = grant(id, false, reach);
            let gave = to_next(&before(&[covering.was], &[]), &asked);
            assert_eq!(gave, Answered::Given, "{} to {id}", covering.was);
            let refused = to_next(&before(&[], &[covering.was]), &asked);
            assert_eq!(refused, Answered::Refused, "{} to {id}", covering.was);
        }
    }
}

#[test]
fn one_it_now_needs_and_was_refused_is_asked_for() {
    let was = before(&[], &["agents.import"]);
    let needed = grant("files.read", true, Reach::Everything);
    assert_eq!(to_next(&was, &needed), Answered::Never);
}

#[test]
fn nothing_is_given_past_the_folder_the_older_one_was_held_to() {
    let was = before(&["agents.write"], &[]);
    for id in ["docs.add", "docs.organize"] {
        for reach in [Reach::Everything, Reach::Folder("Trips".to_owned())] {
            assert_eq!(to_next(&was, &grant(id, false, reach)), Answered::Never);
        }
    }
}

#[test]
fn it_holds_once_as_a_plugin_goes_from_the_first_minor_to_the_next() {
    let asked = grant("mirror.out", false, Reach::Everything);
    let mut was = before(&["agents.write"], &[]);
    let still = answered(&was, &Version::new(1, 0, 0), &asked);
    assert_eq!(still, Answered::Never);
    was.api = "1.1.0".to_owned();
    assert_eq!(to_next(&was, &asked), Answered::Never);
}

#[test]
fn nobody_is_given_what_no_older_one_gave() {
    let every: Vec<&str> = COVERINGS.iter().map(|one| one.was).collect();
    let was = before(&every, &[]);
    let covered = |id: &str| COVERINGS.iter().any(|one| one.now.contains(&id));
    let delicate = [
        "secrets.pass",
        "sends.confirmed",
        "talks.open",
        "talks.send",
    ];
    assert!(!delicate.into_iter().any(covered));
    for id in all().map(|rule| rule.id).filter(|id| !covered(id)) {
        let asked = grant(id, false, Reach::Everything);
        assert_eq!(to_next(&was, &asked), Answered::Never, "{id}");
    }
}

#[test]
fn an_update_goes_on_with_no_question_over_what_was_already_given() {
    let was = before(&["agents.read"], &[]);
    let next = [asks("store.own", "")];
    assert_eq!(after(&was, "1.1.0", &next), (one("store.own"), vec![]));
    assert_eq!(after(&was, "1.0.0", &next), (vec![], one("store.own")));
}

#[test]
fn running_programs_is_asked_for_whatever_it_did_with_hooks() {
    let was = before(&["agents.hooks"], &[]);
    let now = after(&was, "1.1.0", &[asks("processes.run", "")]);
    assert_eq!(now, (vec![], one("processes.run")));
}

#[test]
fn a_permission_that_was_there_already_is_never_turned_on_by_another() {
    let was = before(&["agents.read"], &["store.own"]);
    let now = after(&was, "1.1.0", &[asks("store.own", "")]);
    assert_eq!(now, (vec![], vec![]));
}
