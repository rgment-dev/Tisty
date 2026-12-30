use tisty_core::event::{Resolve, StepRef};
use tisty_core::model::{Cadence, Repeat, Status, Unit};

use super::*;

impl Room {
    fn closed(&self, task: TaskId) -> Tended {
        let args = json!({"id": task.to_string()});
        self.close(&closer(), args).ok().unwrap()
    }

    fn reopened(&self, task: TaskId) -> Tended {
        let args = json!({"id": task.to_string(), "reopen": true});
        self.close(&closer(), args).ok().unwrap()
    }

    fn refused_close(&self, task: TaskId, reopen: bool) -> Fault {
        let args = json!({"id": task.to_string(), "reopen": reopen});
        let before = self.written();
        let fault = self
            .close(&closer(), args)
            .err()
            .expect("it was let through");
        assert_eq!(self.written(), before, "a refused call wrote");
        fault
    }

    pub(super) fn repeating(&self, title: &str) -> TaskId {
        let mut d = TaskAdd::new(title, "a0");
        d.date = Some(day("2031-03-01"));
        d.repeat = Some(Repeat::due(Cadence {
            every: 1,
            unit: Unit::Week,
        }));
        d.for_person = true;
        self.add(d)
    }
}

#[test]
fn closing_a_task_closes_it_as_done_and_closing_it_again_does_nothing() {
    let room = room();
    let task = room.task("Water the plants", None);

    let said = room.closed(task);

    assert_eq!(said.things, [task]);
    assert!(said.told.is_some());
    assert_eq!(room.on_disk(task).status, Status::Done);

    let before = room.written();
    let again = room.closed(task);
    assert!(again.told.is_none());
    assert_eq!(again.things, [task]);
    assert_eq!(room.written(), before);
}

#[test]
fn closing_one_that_repeats_makes_the_next_and_brings_both_back() {
    let room = room();
    let task = room.repeating("Water the plants");

    let said = room.closed(task);

    assert_eq!(said.things.len(), 2);
    assert_eq!(said.things[0], task);
    let next = room.on_disk(said.things[1]);
    assert_eq!(next.after, Some(task));
    assert!(next.is_open());
    assert_eq!(next.date, Some(day("2031-03-08")));
}

#[test]
fn reopening_a_done_task_opens_it_and_reopening_an_open_one_does_nothing() {
    let room = room();
    let task = room.task("Water the plants", None);
    let before = room.written();
    assert!(room.reopened(task).told.is_none());
    assert_eq!(room.written(), before);
    room.closed(task);

    let said = room.reopened(task);

    assert!(said.told.is_some());
    assert_eq!(said.things, [task]);
    assert_eq!(room.on_disk(task).status, Status::Open);
}

#[test]
fn a_task_an_agent_said_done_is_not_closed_for_the_person() {
    let room = room();
    let task = room.task("Water the plants", None);
    room.open_to_agents(task);
    room.by_agent(Op::TaskResolve {
        id: task,
        d: Resolve::new(Ulid::generate()),
    });
    assert!(room.now(task).resolved.is_some());

    assert_eq!(room.refused_close(task, false), waits_for_the_person());
    assert!(room.now(task).is_open());
}

#[test]
fn a_task_with_a_step_said_done_is_not_closed_until_it_is_answered() {
    let room = room();
    let task = room.task("Water the plants", None);
    let step = room.steps(task, &["Fill the can"])[0];
    room.by_agent(Op::StepSaid {
        id: task,
        d: StepRef { step },
    });

    assert_eq!(room.refused_close(task, false), waits_for_the_person());

    room.tick(task, step);
    room.closed(task);
    assert!(!room.on_disk(task).is_open());
}

#[test]
fn a_task_with_open_parts_is_not_closed_until_they_are() {
    let room = room();
    let whole = room.task("Move house", None);
    let mut d = TaskAdd::new("Pack", "a1");
    d.part_of = Some(whole);
    d.for_person = true;
    let part = room.add(d);
    assert_eq!(room.now(part).part_of, Some(whole));

    assert_eq!(room.refused_close(whole, false), waits_for_the_person());

    room.closed(part);
    room.closed(whole);
    assert!(!room.on_disk(whole).is_open());
}

#[test]
fn a_done_task_an_agent_asked_to_reopen_is_not_reopened_for_the_person() {
    let room = room();
    let task = room.task("Water the plants", None);
    room.commit(Op::TaskDone {
        id: task,
        filled: false,
    });
    room.by_agent(Op::TaskReopenAsk {
        id: task,
        d: Resolve::new(Ulid::generate()),
    });
    assert!(room.now(task).reopen_asked.is_some());

    assert_eq!(room.refused_close(task, true), waits_for_the_person());
    assert!(!room.now(task).is_open());
}
