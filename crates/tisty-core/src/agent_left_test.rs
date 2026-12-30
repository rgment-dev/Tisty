use super::*;
use crate::event::{DocAdd, Op, StepAdd, TaskAdd};

fn at(second: i64) -> Timestamp {
    Timestamp::from_second(1_798_000_000 + second).unwrap()
}

fn said(by: &str, second: i64, op: Op) -> Event {
    Event::new(DeviceId(by.into()), at(second), op)
}

fn leaves(by: &str, second: i64, of: Thing, start: Option<&str>, summed: Option<&str>) -> Event {
    let d = AgentLeft {
        of,
        start_here: start.map(|one| Some(one.to_owned())),
        compacted: summed.map(|one| Some(one.to_owned())),
    };
    said(by, second, Op::AgentLeft { d })
}

fn with_a_task(id: Ulid) -> State {
    let mut state = State::default();
    state.apply(&said(
        "dev_a",
        1,
        Op::TaskAdd {
            id,
            d: TaskAdd::new("Work", "a0"),
        },
    ));
    state
}

fn with_a_doc(id: Ulid) -> State {
    let mut state = State::default();
    state.apply(&said(
        "dev_a",
        1,
        Op::DocAdd {
            id,
            d: DocAdd {
                file: "doc-0001".into(),
                order: "a0".into(),
                ..Default::default()
            },
        },
    ));
    state
}

#[test]
fn two_computers_that_leave_different_halves_keep_both_in_either_order() {
    let id = Ulid::generate();
    let one = leaves("dev_a", 10, Thing::Task(id), Some("go on"), None);
    let two = leaves("dev_b", 11, Thing::Task(id), None, Some("summed"));

    for order in [[&one, &two], [&two, &one]] {
        let mut state = with_a_task(id);
        order.iter().for_each(|event| state.apply(event));
        let left = &state.agent_left[&id];
        assert_eq!(left.start_here.as_ref().unwrap().text, "go on");
        assert_eq!(left.compacted.as_ref().unwrap().text, "summed");
    }
}

#[test]
fn a_shape_this_build_does_not_know_is_read_and_changes_nothing() {
    let id = Ulid::generate();
    let kept = leaves("dev_a", 10, Thing::Task(id), Some("go on"), None);
    let mut state = with_a_task(id);
    state.apply(&kept);
    let before = state.agent_left.clone();
    let of = serde_json::to_value(&kept).unwrap()["d"]["of"].clone();

    for d in [
        serde_json::json!({ "of": of, "start_here": 7, "compacted": { "text": "x" } }),
        serde_json::json!({ "of": of, "start_here": ["x"], "other": "y" }),
        serde_json::json!({ "of": of }),
        serde_json::json!({ "of": 7, "start_here": "x" }),
        serde_json::json!({ "of": { "planet": 1 }, "start_here": "x" }),
        serde_json::json!({ "of": "planet:mars", "start_here": "x" }),
        serde_json::json!("words"),
        serde_json::json!(7),
    ] {
        let mut line = serde_json::to_value(&kept).unwrap();
        line["d"] = d;
        let read: Event = serde_json::from_str(&line.to_string())
            .unwrap_or_else(|why| panic!("{line} was refused: {why}"));
        state.apply(&read);
        assert_eq!(state.agent_left, before, "{line}");
    }
}

#[test]
fn a_line_whose_words_are_null_is_read_and_changes_nothing() {
    let id = Ulid::generate();
    let kept = leaves("dev_a", 10, Thing::Task(id), Some("go on"), None);
    let mut state = with_a_task(id);
    state.apply(&kept);
    let before = state.agent_left.clone();
    let mut line = serde_json::to_value(&kept).unwrap();
    line["d"] = serde_json::Value::Null;

    let read: Event = serde_json::from_str(&line.to_string())
        .unwrap_or_else(|why| panic!("{line} was refused: {why}"));
    state.apply(&read);
    assert_eq!(state.agent_left, before, "{line}");
}

#[test]
fn what_was_left_about_a_task_goes_when_the_task_is_deleted() {
    let id = Ulid::generate();
    let left = leaves("dev_a", 10, Thing::Task(id), Some("go on"), None);
    let mut state = with_a_task(id);
    state.apply(&left);
    assert!(state.agent_left.contains_key(&id));

    state.apply(&said("dev_a", 11, Op::TaskDelete { id }));
    assert!(state.agent_left.is_empty());

    state.apply(&leaves("dev_b", 12, Thing::Task(id), Some("late"), None));
    assert!(state.agent_left.is_empty(), "a late word brought it back");
}

#[test]
fn what_was_left_about_a_document_goes_when_it_is_deleted_or_purged() {
    let id = Ulid::generate();
    let left = leaves("dev_a", 10, Thing::Doc(id), Some("go on"), None);

    let mut state = with_a_doc(id);
    state.apply(&left);
    assert!(state.agent_left.contains_key(&id));
    state.apply(&said("dev_a", 11, Op::DocDelete { id }));
    assert!(state.agent_left.is_empty(), "deleted");

    let mut state = with_a_doc(id);
    state.apply(&left);
    state.apply(&said("dev_a", 11, Op::DocTrash { id, with: None }));
    assert!(
        state.agent_left.contains_key(&id),
        "the trash can give it back"
    );
    state.apply(&said("dev_a", 12, Op::DocPurge { id, thrown: at(11) }));
    assert!(state.agent_left.is_empty(), "purged");
}

#[test]
fn leaving_words_is_optional_belongs_to_no_entity_and_moves_nothing_of_the_task() {
    let id = Ulid::generate();
    let mut state = with_a_task(id);
    state.apply(&said(
        "dev_a",
        2,
        Op::StepAdd {
            id,
            d: StepAdd {
                step: Ulid::generate(),
                text: "Do".into(),
                order: "a1".into(),
            },
        },
    ));
    let before = state.tasks.clone();
    let left = leaves("dev_b", 10, Thing::Task(id), Some("go on"), Some("summed"));

    state.apply(&left);

    assert!(left.op.is_optional());
    assert_eq!(left.op.about_whom(), None);
    assert_eq!(left.op.layer(), None);
    assert_eq!(left.entity_id(), None);
    assert_eq!(state.tasks, before);
    assert!(state.agent_left.contains_key(&id));
}
