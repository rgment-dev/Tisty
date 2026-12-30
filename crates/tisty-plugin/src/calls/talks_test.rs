use serde_json::json;

use super::super::read;
use super::*;

#[test]
fn an_agent_is_opened_in_the_terminal_with_no_conversation() {
    let asked: TalksHandOff = read(&json!({})).unwrap();
    assert!(asked.agent.0.is_none() && asked.of.0.is_none() && asked.first_line.0.is_none());

    let task = json!({ "task": ulid::Ulid::generate().to_string() });
    let asked = json!({ "agent": "helper", "of": task, "firstLine": "Go on with this" });
    let asked: TalksHandOff = read(&asked).unwrap();
    assert_eq!(asked.agent.0.unwrap().as_str(), "helper");
    assert!(matches!(asked.of.0, Some(Thing::Task { .. })));

    let talk = ulid::Ulid::generate().to_string();
    assert!(read::<TalksHandOff>(&json!({ "talk": talk })).is_err());
    assert!(read::<TalksHandOff>(&json!({ "firstLine": "one\ntwo" })).is_err());
}
