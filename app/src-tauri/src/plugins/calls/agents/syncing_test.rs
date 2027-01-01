use serde_json::json;
use tisty_core::api::syncing::agents::Ledger;
use tisty_plugin::bridge::Method;
use tisty_plugin::manifest::{Reach, Root};

use super::super::tests::{Lent, grant, holding, lend, room_with_yes};
use super::*;
use crate::answers::agents_sync::tests::{
    HERE, every_agent_file, nobody_shows_the_folder, room, shows_the_folder,
};
use crate::answers::agents_sync::turned;
use crate::held;
use tisty_plugin::record::Installed;
use tisty_plugin::trust::Provenance;

fn writer() -> Installed {
    holding(vec![
        grant("agents.write", Reach::Everything),
        grant("docs.read", Reach::Root(Root::Agents)),
    ])
}

fn runs(lent: &Lent) -> Result<Value, Refused> {
    lent.ask(&writer(), Method::AgentsRunSync, json!({}))
}

fn turns(lent: &Lent, args: Value) -> Result<Value, Refused> {
    lent.ask(&writer(), Method::AgentsSetSync, args)
}

fn switched(lent: &Lent, assistant: Option<&str>, on: bool) {
    let session = held(&lent.session);
    let mut ledger = Ledger::open(session.paths.data(), HERE);
    match assistant {
        Some(id) => ledger.turn(id, on),
        None => ledger.turn_all(on),
    }
    ledger.keep(session.paths.data()).unwrap();
}

#[test]
fn before_the_first_yes_it_is_left_to_the_window_to_ask_for_it() {
    let lent = lend(room());
    assert_eq!(runs(&lent), Ok(Value::Null));
    for on in [true, false] {
        for args in [json!({ "on": on }), json!({ "on": on, "agent": "claude" })] {
            assert_eq!(turns(&lent, args.clone()), Ok(Value::Null), "{args}");
        }
    }
}

#[test]
fn a_whole_folder_paused_syncs_only_once_it_is_resumed_whole() {
    let lent = lend(room_with_yes());
    assert_eq!(runs(&lent), Ok(Value::Null));
    switched(&lent, None, false);

    assert_eq!(runs(&lent), Err(Refused::AgentsOff));
    let one = |on: bool| turns(&lent, json!({ "on": on, "agent": "claude" }));
    assert_eq!(one(true), Err(Refused::AgentsOff));
    assert_eq!(one(false), Ok(Value::Null));
    assert_eq!(turns(&lent, json!({ "on": true })), Ok(Value::Null));
}

#[test]
fn one_assistant_paused_leaves_the_rest_syncing() {
    let lent = lend(room_with_yes());
    let one = |on: bool| turns(&lent, json!({ "on": on, "agent": "claude" }));
    assert_eq!(one(false), Ok(Value::Null));
    switched(&lent, Some("claude"), false);
    assert_eq!(runs(&lent), Ok(Value::Null));
    assert_eq!(one(true), Ok(Value::Null));
}

#[test]
fn an_assistant_this_computer_has_not_is_missing_and_none_is_kept_by_that_name() {
    let lent = lend(room_with_yes());
    for id in ["gemini", "nobody", "", "Claude"] {
        let said = turns(&lent, json!({ "on": false, "agent": id }));
        assert!(
            matches!(said, Err(Refused::Missing | Refused::Invalid)),
            "{id}: {said:?}"
        );
    }
    let session = held(&lent.session);
    assert!(Ledger::open(session.paths.data(), HERE).syncs("nobody"));
}

#[test]
fn with_nobody_keeping_the_folder_it_may_be_paused_and_nothing_else() {
    let lent = lend(room_with_yes());
    let paths = held(&lent.session).paths.clone();
    nobody_shows_the_folder(&paths);
    assert_eq!(runs(&lent), Err(Refused::AgentsOff));
    assert_eq!(turns(&lent, json!({ "on": true })), Err(Refused::AgentsOff));
    assert_eq!(turns(&lent, json!({ "on": false })), Ok(Value::Null));

    shows_the_folder(&paths, "agents", Provenance::ReviewedToChangeTisty);
    assert_eq!(runs(&lent), Ok(Value::Null));
}

#[test]
fn only_who_reads_the_folder_syncs_it() {
    let lent = lend(room_with_yes());
    let blind = holding(vec![grant("agents.write", Reach::Everything)]);
    for (method, args) in [
        (Method::AgentsRunSync, json!({})),
        (Method::AgentsSetSync, json!({ "on": false })),
    ] {
        let said = lent.ask(&blind, method, args);
        assert_eq!(said, Err(Refused::Denied), "{method:?}");
    }
}

#[test]
fn a_turn_says_which_way() {
    let lent = lend(room_with_yes());
    for args in [
        json!({}),
        json!({ "agent": "claude" }),
        json!({ "on": "no" }),
    ] {
        let said = turns(&lent, args.clone());
        assert_eq!(said, Err(Refused::Invalid), "{args}");
    }
}

#[test]
fn pausing_leaves_every_file_of_the_assistants_as_it_was() {
    let room = room_with_yes();
    let was = every_agent_file(&room);
    assert!(!was.is_empty());
    for assistant in [Some("claude"), None] {
        turned(&room.session, &room.homes, HERE, assistant, false).unwrap();
        assert_eq!(every_agent_file(&room), was, "{assistant:?}");
    }
}
