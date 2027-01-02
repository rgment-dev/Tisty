use tisty_core::Op;
use tisty_core::event::DocAdd;
use tisty_plugin::family::door;
use tisty_plugin::family::testing::early;
use tisty_plugin::record::Installed;

use super::*;
use crate::held;
use crate::plugins::door::bridge::called;
use crate::plugins::door::pass::let_in;

const DOCS: &str = "docs.read";
const PRIVATE: &str = "docs.private";
const TASKS: &str = "tasks.read";
const SEND: &str = "talks.send";

fn holding(granted: &[&str]) -> Installed {
    let granted = granted
        .iter()
        .map(|id| json!({ "id": id, "required": false, "reach": "everything" }));
    let granted: Vec<_> = granted.collect();
    let record = json!({
        "id": "talks-along", "name": "Along", "version": "1.0.0", "api": "1.1.0", "print": "abc",
        "provenance": "reviewed", "declared": granted, "granted": granted,
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}

fn with_a_doc(room: &std::path::Path) -> (Mutex<Session>, Thing) {
    let paths = tisty_core::Paths::new(room.join("data"), room.join("config"));
    let session = Mutex::new(Session::at(paths).unwrap());
    let mut now = held(&session);
    let (docs, device) = (now.paths.docs(), now.config.device_id.clone());
    let one = tisty_core::docs::create(&docs, &device, "# Trip\n\nA quay.\n").unwrap();
    let d = DocAdd {
        file: one.id.clone(),
        order: one.id.clone(),
        ..DocAdd::default()
    };
    let id = ulid::Ulid::generate();
    now.commit(Op::DocAdd { id, d }).unwrap();
    drop(now);
    let doc = serde_json::from_value(json!({ "doc": one.id })).unwrap();
    (session, doc)
}

// None of them is let in yet, so the door that opens them is named here.
fn calling(record: Installed, call: &str) -> Pass {
    let_in(record, Method::Next(door(call).unwrap())).unwrap()
}

#[test]
fn what_goes_along_ends_with_the_leave_that_let_it_be_read_and_with_no_other() {
    let _early = early();
    let room = tempfile::tempdir().unwrap();
    let (session, doc) = with_a_doc(room.path());
    let pass = calling(holding(&[SEND, DOCS, TASKS]), SEND);
    let approved = Approved::default();
    assert!(approved.open(holding(&[SEND, DOCS, TASKS])));
    let along = Along::of(&pass, (&session, Reads(called)), &approved, &|| false);

    assert!(matches!(along.brings(&doc), Ok(Beside::Text(said)) if said.contains("A quay.")));
    assert!(!along.ended());

    approved.open(holding(&[SEND, DOCS]));
    assert!(!along.ended());
    approved.open(holding(&[SEND, DOCS, TASKS, PRIVATE]));
    assert!(!along.ended());
    approved.open(holding(&[SEND, TASKS]));
    assert!(along.ended());
}

#[test]
fn a_thing_it_may_not_read_does_not_go_along_and_ends_nothing() {
    let _early = early();
    let room = tempfile::tempdir().unwrap();
    let (session, doc) = with_a_doc(room.path());
    let pass = calling(holding(&[SEND, TASKS]), SEND);
    let approved = Approved::default();
    assert!(approved.open(holding(&[SEND, TASKS])));
    let along = Along::of(&pass, (&session, Reads(called)), &approved, &|| false);

    assert!(along.brings(&doc).is_err());
    approved.open(holding(&[SEND]));
    assert!(!along.ended());
}
