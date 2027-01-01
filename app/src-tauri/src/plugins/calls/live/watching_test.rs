use serde_json::json;
use tisty_plugin::bridge::Method;

use super::*;
use crate::plugins::kept::watches::testing::{holding, key};

fn refused(record: &Installed, method: &str, args: Value) -> Fault {
    watch_of(record, method, args).map(|_| ()).unwrap_err()
}

#[test]
fn only_what_the_plugin_may_read_is_watched() {
    let record = holding(&["tasks.read", "network.fetch", "processes.run"]);
    for name in [
        "network.fetch",
        "processes.run",
        "live.watch",
        "ui.copy",
        "no.such",
    ] {
        assert_eq!(
            refused(&record, name, json!({})).why,
            Refused::Unfit,
            "{name}"
        );
    }
    for name in [
        "docs.list",
        "docs.draw",
        "links.getNetwork",
        "store.get",
        "settings.get",
    ] {
        let why = refused(&record, name, json!({})).why;
        assert_eq!(why, Refused::Denied, "{name}");
    }
    let (_, wakes) = watch_of(&record, "tasks.list", Value::Null).unwrap();
    assert_eq!(wakes, ["tasks", "docs"]);
}

#[test]
fn it_comes_whole_so_no_page_of_it_is_asked_for() {
    let record = holding(&["tasks.read"]);
    let after = json!({ "after": "01JH2Z8Q4W3N7RV5KX0M9TCDEF" });
    assert_eq!(refused(&record, "tasks.list", after).why, Refused::Invalid);
    assert!(watch_of(&record, "tasks.list", json!({ "after": null })).is_ok());
    assert_eq!(
        refused(&record, "tasks.list", json!([])).why,
        Refused::Invalid
    );
    let long = json!({ "list": "x".repeat(LONGEST_ARGS) });
    assert_eq!(refused(&record, "tasks.list", long).why, Refused::TooBig);
}

#[test]
fn a_reach_that_changed_meanwhile_ends_it_only_when_it_may_no_longer_be_read() {
    let method = Method::TasksList;
    assert_eq!(cut_off(None, method), Refused::Stopped);
    let less = holding(&["docs.read"]);
    assert!(matches!(cut_off(Some(&less), method), Refused::Lacks(_)));
    assert_eq!(
        cut_off(Some(&holding(&["tasks.read"])), method),
        Refused::Busy
    );
}

#[test]
fn only_what_one_of_its_reads_asked_for_ends_the_answer() {
    let given = |all: &[&str]| {
        let mut record = holding(all);
        record.api = "1.1.0".to_owned();
        record
    };
    let all = ["history.read", "docs.read", "tasks.read"];
    let read = || again(&given(&all))(Method::named("history.list").unwrap()).unwrap();
    let asked = [read(), read()];
    assert!(asked[1].holds("docs.read"));

    let stands_with = |left: &[&str]| {
        let approved = Approved::default();
        assert!(approved.open(given(left)));
        all_stand(&asked, &approved)
    };
    assert!(stands_with(&all));
    assert!(stands_with(&["history.read", "docs.read"]));
    assert!(!stands_with(&["history.read", "tasks.read"]));
    assert!(!stands_with(&["docs.read", "tasks.read"]));
}

#[test]
fn what_is_watched_is_never_told_as_pressed_and_always_waits_as_the_read_it_is() {
    let args = json!({ "of": { "doc": "x" } });
    for name in ["tasks.list", "docs.draw", "store.getAll", "history.list"] {
        let method = Method::named(name).unwrap();
        let (asked, with, hand) = by_itself(method, &args);
        assert_eq!((asked, with, hand), (method, &args, None), "{name}");
        assert!(patience(method).is_some(), "{name}");
    }
}

#[test]
fn the_versions_of_a_file_outside_are_not_watched_and_those_of_a_document_are() {
    let who = holding(&["history.read", "files.read"]);
    let file = json!({ "of": { "place": "notes", "file": "a.txt" } });
    assert_eq!(refused(&who, "history.list", file).why, Refused::Unfit);
    let doc = json!({ "of": { "doc": "4nnctnme-0354" } });
    assert!(watch_of(&who, "history.list", doc).is_ok());
}

#[test]
fn a_plugin_of_the_next_api_holding_nothing_watches_its_places_and_is_told_as_they_move() {
    let record = json!({
        "id": "kanban-board", "name": "Kanban", "version": "1.0.0", "api": "1.1.0",
        "print": "abc", "provenance": "loose", "declared": [], "granted": [],
    });
    let who = Installed::read(record.to_string().as_bytes()).unwrap();
    for name in ["live.watch", "live.drop"] {
        let door = tisty_plugin::family::door(name).unwrap();
        assert!(again(&who)(Method::Next(door)).is_ok(), "{name}");
    }

    let (watch, wakes) = watch_of(&who, "places.list", Value::Null).unwrap();
    assert_eq!(wakes, ["places", "tasks", "docs"]);
    let watches = Watches::default();
    let mine = key("main", "kanban-board", "places");
    watches.begin(mine.clone(), watch).unwrap();
    let kept = watches.kept(&mine).unwrap();

    let none = json!({ "items": [], "next": null });
    let one = json!({ "items": [{ "id": "notes" }], "next": null });
    assert_eq!(kept.news(none.clone(), true).unwrap().value, none);
    assert_eq!(kept.news(none, false), None);
    assert_eq!(kept.news(one.clone(), false).unwrap().value, one);

    watches.end(|key| *key == mine);
    assert!(!watches.any());
}
