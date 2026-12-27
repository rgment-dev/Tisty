use std::collections::BTreeMap;

use super::*;

fn mode(named: &str) -> Door {
    Door::Mode(named.to_owned())
}

fn said(door: &str) -> Result<Door, &'static str> {
    Door::try_from(door.to_owned())
}

fn holding(all: &[(&Door, &str)]) -> Keys {
    all.iter()
        .map(|(door, keys)| ((*door).clone(), (*keys).to_owned()))
        .collect()
}

fn picked(all: &[(&str, &str)]) -> BTreeMap<String, String> {
    all.iter()
        .map(|(mode, keys)| ((*mode).to_owned(), (*keys).to_owned()))
        .collect()
}

fn named(all: &[&str]) -> Vec<String> {
    all.iter().map(|one| (*one).to_owned()).collect()
}

#[test]
fn a_door_is_a_task_or_a_mode_of_a_plugin() {
    assert_eq!(said("task"), Ok(Door::Task));
    assert_eq!(said("plugin:notebook/jot"), Ok(mode("notebook/jot")));
    for door in [Door::Task, mode("notebook/jot")] {
        assert_eq!(said(&door.named()), Ok(door));
    }
}

#[test]
fn anything_else_is_refused_and_never_taken_for_a_task() {
    for door in [
        "",
        "idea",
        "Task",
        "plugin:",
        "plugin:a",
        "plugin:/b",
        "plugin:a/",
    ] {
        assert!(said(door).is_err(), "{door:?}");
        assert!(
            serde_json::from_value::<Door>(serde_json::json!(door)).is_err(),
            "{door:?}"
        );
    }
    assert_eq!(
        serde_json::from_value::<Door>(serde_json::json!("plugin:a/b")).unwrap(),
        mode("a/b")
    );
}

#[test]
fn a_task_and_a_mode_never_offer_the_same_keys_and_every_mode_offers_the_same() {
    let none = Keys::new();
    let task = free(&Door::Task, &none);
    let one = free(&mode("notebook/jot"), &none);

    assert!(!task.is_empty() && !one.is_empty());
    assert!(
        task.iter().all(|keys| !one.contains(keys)),
        "{task:?} {one:?}"
    );
    assert_eq!(free(&mode("diary/note"), &none), one);
}

#[test]
fn what_another_door_holds_is_not_offered_and_what_a_door_holds_itself_is() {
    let (one, other) = (mode("notebook/jot"), mode("diary/note"));
    let all = free(&one, &Keys::new());
    let now = holding(&[(&one, all[0]), (&other, all[1])]);

    let offered = free(&one, &now);

    assert!(offered.contains(&all[0]), "{offered:?}");
    assert!(!offered.contains(&all[1]), "{offered:?}");
    assert_eq!(offered.len(), all.len() - 1);
}

#[test]
fn the_keys_of_a_mode_that_went_are_let_go_and_those_of_a_task_stay() {
    let (kept, gone) = (mode("notebook/jot"), mode("diary/note"));
    let now = holding(&[
        (&Door::Task, "Ctrl+Shift+T"),
        (&kept, "Ctrl+Alt+J"),
        (&gone, "Ctrl+Alt+K"),
    ]);

    let (let_go, taken) = owed(&now, &named(&["notebook/jot"]), &picked(&[]));

    assert_eq!(let_go, [gone]);
    assert!(taken.is_empty(), "{taken:?}");
}

#[test]
fn a_new_mode_takes_the_keys_picked_for_it_and_no_other() {
    let modes = named(&["diary/note", "ledger/line", "notebook/jot"]);
    let kept = picked(&[
        ("notebook/jot", "Ctrl+Alt+J"),
        ("ledger/line", "off"),
        ("gone/away", "Ctrl+Alt+K"),
    ]);

    let (let_go, taken) = owed(&Keys::new(), &modes, &kept);

    assert!(let_go.is_empty());
    assert_eq!(
        taken,
        [("notebook/jot".to_owned(), "Ctrl+Alt+J".to_owned())]
    );
}

#[test]
fn keys_already_held_are_not_taken_twice() {
    let held = mode("notebook/jot");
    let now = holding(&[(&held, "Ctrl+Alt+J")]);

    let (let_go, taken) = owed(
        &now,
        &named(&["notebook/jot"]),
        &picked(&[("notebook/jot", "Ctrl+Alt+J")]),
    );

    assert!(
        let_go.is_empty() && taken.is_empty(),
        "{let_go:?} {taken:?}"
    );
}
