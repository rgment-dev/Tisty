use tisty_plugin::bridge::Method;
use tisty_plugin::family::{Does, doors};

use super::*;
use crate::plugin_bridge::{Approved, lacks};

#[test]
fn every_call_tisty_answers_has_a_file_that_answers_it_and_one_it_only_tells_has_none_to() {
    for door in doors().filter(|one| one.does != Does::Hears) {
        assert!(answers(door.name).is_some(), "{}", door.name);
    }
    assert!(answers("tasks.list").is_none());
    assert!(answers("tasks").is_none());
}

#[test]
fn a_record_that_says_a_waiting_permission_was_given_opens_nothing() {
    use tisty_plugin::permission::{TABLE, all};
    for one in all().skip(TABLE.len()).map(|one| one.id) {
        let held = tisty_plugin::bridge::holds(&holding(&[one]), one);
        assert_eq!(held, tisty_plugin::bridge::served(one), "{one}");
    }
}

fn holding(granted: &[&str]) -> Installed {
    let held: Vec<Value> = granted
        .iter()
        .map(|id| serde_json::json!({ "id": id, "required": false, "reach": "everything" }))
        .collect();
    let record = serde_json::json!({
        "id": "kanban-board", "name": "Kanban", "version": "1.0.0", "api": "1.1.0",
        "print": "abc", "provenance": "reviewed", "declared": held, "granted": held,
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}

#[test]
fn each_call_is_shut_to_a_plugin_that_holds_every_permission_but_those_that_open_it() {
    let every: Vec<&str> = tisty_plugin::permission::all().map(|one| one.id).collect();
    for door in doors().filter(|one| one.does != Does::Hears) {
        let others: Vec<&str> = every
            .iter()
            .copied()
            .filter(|id| !door.any.contains(id))
            .collect();
        let shut = lacks::person(&holding(&others), Method::Next(door));
        assert_eq!(shut.is_none(), door.any.is_empty(), "{}", door.name);
        for id in door.any {
            let open = lacks::person(&holding(&[id]), Method::Next(door));
            let given = tisty_plugin::bridge::served(id);
            assert_eq!(
                open.is_none(),
                given || door.any.is_empty(),
                "{} with {id}",
                door.name
            );
        }
    }
}

#[test]
fn a_call_ends_when_anything_it_may_lean_on_is_taken_back() {
    let compare = tisty_plugin::family::door("history.compare").unwrap();
    let approved = Approved::default();
    let record = holding(&["docs.read", "tasks.read"]);
    assert!(approved.open(record.clone()));
    let stands = || approved.stands(&record, Method::Next(compare));
    assert!(stands());

    approved.renew(holding(&[
        "docs.read",
        "tasks.read",
        "store.own",
        "links.read",
    ]));
    assert!(stands());

    approved.renew(holding(&["tasks.read"]));
    assert!(!stands());
}
