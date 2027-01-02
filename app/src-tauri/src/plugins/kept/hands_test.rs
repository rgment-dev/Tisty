use serde_json::json;
use tisty_core::Op;
use tisty_core::event::{DeviceKind, Event, Way, Whence};

use super::*;

const ME: &str = "dev_me";
const ROBOT: &str = "dev_robot";

fn named(one: &str) -> DeviceId {
    DeviceId(one.into())
}

fn with_an_agent() -> State {
    let mut state = State::default();
    let op = Op::DeviceJoin {
        d: named(ROBOT),
        k: Some(DeviceKind::Agent),
        p: None,
    };
    state.apply(&Event::new(named(ROBOT), jiff::Timestamp::UNIX_EPOCH, op));
    state
}

fn told(worded: Option<Worded>, by: &str, via: Option<&str>) -> serde_json::Value {
    let said = wrote(
        &with_an_agent(),
        "scribe",
        worded.as_ref(),
        (Some(&named(by)), via),
    );
    serde_json::to_value(said).unwrap()
}

fn penned(by: &str, via: Option<&str>) -> Option<Worded> {
    Some(Worded::By(
        Whence::by(Way::Approved)
            .penned(&named(by), via)
            .penned
            .unwrap(),
    ))
}

#[test]
fn words_are_told_of_whoever_wrote_them() {
    let scribe = json!({ "kind": "plugin", "name": "scribe" });
    let robot = json!({ "kind": "agent", "name": null });
    let person = json!({ "kind": "person", "name": null });

    assert_eq!(told(None, ME, None), person);
    assert_eq!(told(None, ME, Some("plugin:scribe")), scribe);
    assert_eq!(told(None, ROBOT, None), robot);
    assert_eq!(told(None, ROBOT, Some("codex"))["kind"], "agent");
}

#[test]
fn what_the_person_took_is_told_of_whoever_proposed_it() {
    let scribe = json!({ "kind": "plugin", "name": "scribe" });
    let robot = json!({ "kind": "agent", "name": null });

    assert_eq!(told(penned(ME, Some("plugin:scribe")), ME, None), scribe);
    assert_eq!(told(penned(ROBOT, None), ME, None), robot);
}

#[test]
fn another_plugin_is_told_of_without_its_name() {
    let another = json!({ "kind": "plugin", "name": null });
    assert_eq!(told(None, ME, Some("plugin:kanban")), another);
    assert_eq!(told(penned(ME, Some("plugin:kanban")), ME, None), another);
}

#[test]
fn what_a_file_said_is_told_of_nobody_here() {
    let outside = json!({ "kind": "outside", "name": null });
    assert_eq!(told(Some(Worded::Outside), ME, None), outside);
}
