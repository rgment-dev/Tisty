use std::cell::RefCell;

use tisty_core::event::{StepAdd, TaskAdd};
use tisty_core::model::{Cadence, DateSpec, Repeat, Status, Unit};
use ulid::Ulid;

use super::*;
use crate::Ledger;

fn desk_in(room: &tempfile::TempDir) -> Ledger {
    Ledger::open(tisty_core::Paths::new(
        room.path().join("data"),
        room.path().join("config"),
    ))
    .unwrap()
}

fn noon(day: jiff::civil::Date) -> jiff::ZonedDateTime {
    day.at(12, 0, 0, 0).in_tz("UTC").unwrap()
}

fn on(day: jiff::civil::Date) -> DateSpec {
    DateSpec::floating(day.at(9, 0, 0, 0), "UTC")
}

fn added(desk: &mut Ledger, d: TaskAdd) -> TaskId {
    let id = Ulid::generate();
    desk.commit_all(vec![Op::TaskAdd { id, d }]).unwrap();
    id
}

fn plain(desk: &mut Ledger) -> TaskId {
    added(desk, TaskAdd::new("water the plants", "a0"))
}

#[test]
fn a_plain_task_completed_comes_back_done() {
    let room = tempfile::tempdir().unwrap();
    let mut desk = desk_in(&room);
    let id = plain(&mut desk);

    let task = complete(
        &mut desk,
        id,
        &[],
        None,
        noon(jiff::civil::date(2026, 3, 2)),
        |_, _| {},
    )
    .unwrap();

    assert_eq!(task.status, Status::Done);
    assert_eq!(desk.state().tasks[&id].status, Status::Done);
}

#[test]
fn a_task_reopened_comes_back_open() {
    let room = tempfile::tempdir().unwrap();
    let mut desk = desk_in(&room);
    let id = plain(&mut desk);
    complete(
        &mut desk,
        id,
        &[],
        None,
        noon(jiff::civil::date(2026, 3, 2)),
        |_, _| {},
    )
    .unwrap();

    let task = reopen(&mut desk, id).unwrap();

    assert_eq!(task.status, Status::Open);
}

#[test]
fn a_recurring_task_completed_leaves_the_next_one_open() {
    let room = tempfile::tempdir().unwrap();
    let mut desk = desk_in(&room);
    let day = jiff::civil::date(2026, 3, 2);
    let mut d = TaskAdd::new("take the bins out", "a0");
    d.date = Some(on(day));
    d.repeat = Some(Repeat::due(Cadence {
        every: 1,
        unit: Unit::Week,
    }));
    let id = added(&mut desk, d);

    let done = complete(&mut desk, id, &[], None, noon(day), |_, _| {}).unwrap();

    assert_eq!(done.status, Status::Done);
    let next: Vec<_> = desk
        .state()
        .tasks
        .values()
        .filter(|one| one.id != id && one.is_open() && one.title == "take the bins out")
        .collect();
    assert_eq!(next.len(), 1);
    let at = next[0].date.as_ref().unwrap().at.date();
    assert!(at > day, "the next one is dated {at}");
}

#[test]
fn completing_an_unknown_id_is_refused_as_not_a_task() {
    let room = tempfile::tempdir().unwrap();
    let mut desk = desk_in(&room);

    let refused = complete(
        &mut desk,
        Ulid::generate(),
        &[],
        None,
        noon(jiff::civil::date(2026, 3, 2)),
        |_, _| {},
    )
    .unwrap_err();

    assert_eq!(refused.code, "notATaskId");
}

#[test]
fn a_malformed_task_id_is_refused_as_not_a_task() {
    assert_eq!(task_id("not-an-id").unwrap_err().code, "notATaskId");
    let id = Ulid::generate();
    assert_eq!(task_id(&id.to_string()).unwrap(), id);
}

#[test]
fn the_callback_sees_the_state_before_the_commit_and_the_ops_committed() {
    let room = tempfile::tempdir().unwrap();
    let mut desk = desk_in(&room);
    let id = plain(&mut desk);
    let seen: RefCell<Option<(Status, Vec<Op>)>> = RefCell::new(None);

    complete(
        &mut desk,
        id,
        &[],
        None,
        noon(jiff::civil::date(2026, 3, 2)),
        |state, ops| {
            *seen.borrow_mut() = Some((state.tasks[&id].status, ops.to_vec()));
        },
    )
    .unwrap();

    let (status, ops) = seen.into_inner().unwrap();
    assert_eq!(status, Status::Open);
    assert_eq!(ops, vec![Op::TaskDone { id, filled: false }]);
    assert_eq!(desk.state().tasks[&id].status, Status::Done);
}

fn with_step(desk: &mut Ledger, id: TaskId, text: &str) -> Ulid {
    let step = Ulid::generate();
    let d = StepAdd {
        step,
        text: text.into(),
        order: "a0".into(),
    };
    desk.commit_all(vec![Op::StepAdd { id, d }]).unwrap();
    step
}

fn ticked(desk: &Ledger, id: TaskId, step: Ulid) -> bool {
    desk.state().tasks[&id]
        .steps
        .iter()
        .find(|one| one.id == step)
        .unwrap()
        .done
}

#[test]
fn a_step_marked_done_comes_back_ticked() {
    let room = tempfile::tempdir().unwrap();
    let mut desk = desk_in(&room);
    let id = plain(&mut desk);
    let step = with_step(&mut desk, id, "buy soil");

    let task = step_marked(&mut desk, id, &step.to_string(), true).unwrap();

    assert!(task.steps.iter().any(|one| one.id == step && one.done));
    assert!(ticked(&desk, id, step));
}

#[test]
fn a_ticked_step_marked_undone_comes_back_unticked() {
    let room = tempfile::tempdir().unwrap();
    let mut desk = desk_in(&room);
    let id = plain(&mut desk);
    let step = with_step(&mut desk, id, "buy soil");
    step_marked(&mut desk, id, &step.to_string(), true).unwrap();

    let task = step_marked(&mut desk, id, &step.to_string(), false).unwrap();

    assert!(task.steps.iter().all(|one| !one.done));
    assert!(!ticked(&desk, id, step));
}

#[test]
fn a_step_already_where_it_was_asked_commits_nothing() {
    let room = tempfile::tempdir().unwrap();
    let mut desk = desk_in(&room);
    let id = plain(&mut desk);
    let step = with_step(&mut desk, id, "buy soil");
    let before = desk.state().clone();

    step_marked(&mut desk, id, &step.to_string(), false).unwrap();

    assert_eq!(desk.state(), &before);
}

#[test]
fn an_unknown_step_is_left_alone() {
    let room = tempfile::tempdir().unwrap();
    let mut desk = desk_in(&room);
    let id = plain(&mut desk);
    let step = with_step(&mut desk, id, "buy soil");

    let task = step_marked(&mut desk, id, &Ulid::generate().to_string(), true).unwrap();

    assert_eq!(task.steps.len(), 1);
    assert!(!ticked(&desk, id, step));
    let task = step_marked(&mut desk, id, "not-a-step", true).unwrap();
    assert!(task.steps.iter().all(|one| !one.done));
}

#[test]
fn a_step_of_a_closed_task_is_refused() {
    let room = tempfile::tempdir().unwrap();
    let mut desk = desk_in(&room);
    let id = plain(&mut desk);
    let step = with_step(&mut desk, id, "buy soil");
    complete(
        &mut desk,
        id,
        &[],
        None,
        noon(jiff::civil::date(2026, 3, 2)),
        |_, _| {},
    )
    .unwrap();

    let refused = step_marked(&mut desk, id, &step.to_string(), true).unwrap_err();

    assert_eq!(refused.code, "taskClosed");
    assert!(!ticked(&desk, id, step));
}

#[test]
fn a_step_of_an_unknown_task_is_refused_as_not_a_task() {
    let room = tempfile::tempdir().unwrap();
    let mut desk = desk_in(&room);

    let refused = step_marked(
        &mut desk,
        Ulid::generate(),
        &Ulid::generate().to_string(),
        true,
    )
    .unwrap_err();

    assert_eq!(refused.code, "notATaskId");
}

fn wrote_elsewhere(desk: &Ledger, device: &str, op: Op) {
    use tisty_core::event::{DeviceId, Event};

    let who = DeviceId(device.into());
    let mut event = Event::new(who.clone(), jiff::Timestamp::now(), op);
    event.via = Some(tisty_core::agent::through_plugin("kanban-board"));
    tisty_core::Store::open(desk.paths().store(), who)
        .unwrap()
        .append_event(&event)
        .unwrap();
}

fn made_twice(desk: &mut Ledger) -> (TaskId, TaskId) {
    let (kept, copy) = (Ulid::from_parts(1, 1), Ulid::from_parts(2, 2));
    for (device, id) in [("dev_desk", kept), ("dev_laptop", copy)] {
        let mut d = TaskAdd::new("review the change", "a0");
        d.source = Some("https://github.com/ana/calendar/pull/7".into());
        wrote_elsewhere(desk, device, Op::TaskAdd { id, d });
    }
    desk.reload().unwrap();
    assert_eq!(desk.state().tasks[&copy].twin_of, Some(kept));
    (kept, copy)
}

fn renamed(id: TaskId) -> Op {
    let d = tisty_core::event::TaskPatch {
        title: Some("review it with Ana".into()),
        ..Default::default()
    };
    Op::TaskUpdate { id, d }
}

#[test]
fn a_copy_written_on_a_moment_ago_never_closes_with_the_task_it_was_inside_of() {
    let room = tempfile::tempdir().unwrap();
    let mut desk = desk_in(&room);
    let (kept, copy) = made_twice(&mut desk);
    wrote_elsewhere(&desk, "dev_laptop", renamed(copy));

    let day = noon(jiff::civil::date(2026, 3, 2));
    let task = complete(&mut desk, kept, &[], None, day, |_, _| {}).unwrap();

    assert_eq!(task.status, Status::Done);
    let left = &desk.state().tasks[&copy];
    assert_eq!((left.status, left.twin_of), (Status::Open, None));
}

#[test]
fn a_copy_written_on_a_moment_ago_never_reopens_with_the_task_it_was_inside_of() {
    let room = tempfile::tempdir().unwrap();
    let mut desk = desk_in(&room);
    let (kept, copy) = made_twice(&mut desk);
    let day = noon(jiff::civil::date(2026, 3, 2));
    complete(&mut desk, kept, &[], None, day, |_, _| {}).unwrap();
    assert_eq!(desk.state().tasks[&copy].status, Status::Done);
    wrote_elsewhere(&desk, "dev_laptop", renamed(copy));

    reopen(&mut desk, kept).unwrap();

    assert_eq!(desk.state().tasks[&kept].status, Status::Open);
    assert_eq!(desk.state().tasks[&copy].status, Status::Done);
}

#[test]
fn the_note_a_routine_leaves_when_it_closes_keeps_the_mark_of_its_page() {
    for told in [true, false] {
        let room = tempfile::tempdir().unwrap();
        let mut desk = desk_in(&room);
        let day = jiff::civil::date(2026, 3, 2);
        let mut d = TaskAdd::new("take the bins out", "a0");
        d.date = Some(on(day));
        d.repeat = Some(Repeat::due(Cadence {
            every: 1,
            unit: Unit::Week,
        }));
        let id = added(&mut desk, d);
        {
            let (paths, store, _) = desk.page_and_store();
            store.words_from(Some(tisty_core::event::Whence::default().talking(told)));
            tisty_core::task_docs::wrote(paths, store, id, |_, _| {
                Some("## This time\n\nThe green one.\n".to_string())
            })
            .unwrap();
            store.words_from(None);
        }
        desk.reload().unwrap();

        let done = complete(&mut desk, id, &[], None, noon(day), |_, _| {}).unwrap();

        assert_eq!(done.log[0].body, "The green one.");
        assert_eq!(done.talked.contains(&done.log[0].id), told);
        let (_, store, _) = desk.page_and_store();
        assert_eq!(
            store.telling(tisty_core::event::Telling::None),
            tisty_core::event::Telling::None
        );
    }
}
