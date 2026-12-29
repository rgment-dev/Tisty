use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::Store;
use crate::cache::{Audit, Cache, audit, project};
use crate::event::{
    Body as Text, DeviceId, DeviceKind, DocAdd, Handing, KNOWN_OPS, LogAdd, LogEdit, Mark,
    PageChange, Paged, RecordAdd, Resolve, Restage, Said, StepAdd, StepDrop, StepRef, StepReorder,
    StepText, TaskMove, TaskPatch,
};
use crate::model::{RecordKind, RecordStage, Tag};

const PAGE: &str = "https://example.com/issues/a";
const VIA: &str = "plugin:feeds";

fn id(n: u64) -> TaskId {
    Ulid::from_parts(n, 0)
}

fn at(ms: i64) -> jiff::Timestamp {
    jiff::Timestamp::from_millisecond(ms).unwrap()
}

fn event(ms: i64, device: &str, op: Op) -> Event {
    Event::new(DeviceId(device.into()), at(ms), op)
}

fn page(title: &str) -> TaskAdd {
    let mut d = TaskAdd::new(title, "a0");
    d.source = Some(PAGE.into());
    d
}

fn born(ms: i64, device: &str, task: TaskId, d: TaskAdd) -> Event {
    let mut one = event(ms, device, Op::TaskAdd { id: task, d });
    one.via = Some(VIA.into());
    one
}

fn pair() -> Vec<Event> {
    vec![
        born(1, "dev_a", id(1), page("fix it")),
        born(2, "dev_b", id(2), page("fix it")),
    ]
}

fn twin(state: &State, one: TaskId) -> Option<TaskId> {
    state.tasks[&one].twin_of
}

fn step(text: &str, step: u64) -> StepAdd {
    StepAdd {
        step: id(step),
        text: text.into(),
        order: format!("a{step}"),
    }
}

fn born_with_steps(
    ms: i64,
    device: &str,
    task: TaskId,
    batch: Option<Ulid>,
    steps: &[&str],
) -> Vec<Event> {
    let mut all = vec![born(ms, device, task, page("fix it"))];
    all[0].batch = batch;
    for (n, text) in steps.iter().enumerate() {
        let mut one = event(
            ms + 1 + n as i64,
            device,
            Op::StepAdd {
                id: task,
                d: step(text, 100 + ms as u64 + n as u64),
            },
        );
        one.via = Some(VIA.into());
        one.batch = batch;
        all.push(one);
    }
    all
}

#[test]
fn the_copy_of_another_computer_is_shown_inside_the_first_by_id() {
    let state = State::replay(&pair());

    assert_eq!(twin(&state, id(2)), Some(id(1)));
    assert_eq!(twin(&state, id(1)), None);
    assert_eq!(state.twins_of(id(1)), vec![id(2)]);
    assert_eq!(state.twins_of(id(2)), vec![id(1)]);
    assert_eq!(state.copies().into_iter().collect::<Vec<_>>(), vec![id(2)]);
    assert!(state.tasks[&id(2)].folded());
    assert!(!state.tasks[&id(2)].put_away());
}

#[test]
fn the_first_by_id_shows_whichever_arrives_first() {
    let mut events = pair();
    events.reverse();

    let state = State::replay(&events);

    assert_eq!(twin(&state, id(2)), Some(id(1)));
}

#[test]
fn how_it_was_spelled_placed_or_zoned_does_not_keep_two_copies_apart() {
    let day = |zone: &str| {
        Some(DateSpec::floating(
            "2026-12-30T09:00:00".parse().unwrap(),
            zone,
        ))
    };
    let mut first = page("fix it");
    first.date = day("America/Santiago");
    let mut second = page("fix it");
    second.date = day("Europe/Madrid");
    second.order = "z9".into();
    second.source = Some("https://EXAMPLE.com/issues/a/".into());

    let state = State::replay(&[
        born(1, "dev_a", id(1), first),
        born(2, "dev_b", id(2), second),
    ]);

    assert_eq!(twin(&state, id(2)), Some(id(1)));
}

#[test]
fn what_differs_at_birth_or_in_who_made_it_is_never_paired() {
    type Change = fn(&mut Event);
    fn add(event: &mut Event) -> &mut TaskAdd {
        match &mut event.op {
            Op::TaskAdd { d, .. } => d,
            _ => unreachable!(),
        }
    }
    let changes: [(&str, Change); 14] = [
        ("another plugin", |e| e.via = Some("plugin:mail".into())),
        ("a person", |e| e.via = None),
        ("an assistant", |e| e.via = Some("claude-code".into())),
        ("the same computer", |e| e.device = DeviceId("dev_a".into())),
        ("another page", |e| {
            add(e).source = Some("https://example.com/issues/b".into());
        }),
        ("no page", |e| add(e).source = None),
        ("another title", |e| add(e).title = "fix that".into()),
        ("a day", |e| {
            add(e).date = Some(DateSpec::floating(
                "2026-12-30T09:00:00".parse().unwrap(),
                "UTC",
            ));
        }),
        ("a deadline", |e| {
            add(e).deadline = Some(DateSpec::floating(
                "2026-12-30T09:00:00".parse().unwrap(),
                "UTC",
            ));
        }),
        ("a reminder", |e| {
            add(e).reminders = vec![DateSpec::floating(
                "2026-12-30T09:00:00".parse().unwrap(),
                "UTC",
            )];
        }),
        ("a list", |e| add(e).list = Some(id(50))),
        ("a tag", |e| add(e).tags = vec![Tag::new("work").unwrap()]),
        ("a whole", |e| add(e).part_of = Some(id(51))),
        ("for the person", |e| add(e).for_person = true),
    ];
    for (name, change) in changes {
        let mut events = pair();
        change(&mut events[1]);

        let state = State::replay(&events);

        assert_eq!(twin(&state, id(1)), None, "{name}");
        assert_eq!(twin(&state, id(2)), None, "{name}");
    }
}

#[test]
fn steps_said_at_birth_are_part_of_what_the_two_were_made_with() {
    let pairs = |one: &[&str], other: &[&str]| {
        let mut events = born_with_steps(1, "dev_a", id(1), Some(id(70)), one);
        events.extend(born_with_steps(10, "dev_b", id(2), Some(id(71)), other));
        let state = State::replay(&events);
        assert_eq!(twin(&state, id(1)), None);
        twin(&state, id(2)) == Some(id(1))
    };

    assert!(pairs(&["read", "answer"], &["read", "answer"]));
    assert!(!pairs(&["read", "answer"], &["read", "reply"]));
    assert!(!pairs(&["read", "answer"], &["answer", "read"]));
    assert!(!pairs(&["read", "answer"], &["read"]));
}

#[test]
fn a_step_with_no_batch_of_its_own_is_a_touch_and_not_part_of_the_birth() {
    let mut events = born_with_steps(1, "dev_a", id(1), None, &[]);
    events.extend(born_with_steps(10, "dev_b", id(2), None, &["read"]));

    let state = State::replay(&events);

    assert_eq!(twin(&state, id(2)), None);
    assert_eq!(twin(&state, id(1)), Some(id(2)));
}

fn entry() -> Ulid {
    id(900)
}

fn a_doc(n: u64, shape: impl FnOnce(&mut DocAdd)) -> Op {
    let mut d = DocAdd {
        step_of: None,
        wrote: None,
        guest: false,
        sown: false,
        made: None,
        by: None,
        said: None,
        file: format!("aaaa-{n:04}"),
        order: "a0".into(),
        folder: None,
        page_of: None,
        task_of: None,
        edited: None,
        born_open: false,
    };
    shape(&mut d);
    Op::DocAdd { id: id(n), d }
}

fn with_task(task: TaskId) -> Said {
    Said {
        title: "about it".into(),
        with_task: Some(Some(task)),
        ..Default::default()
    }
}

fn touches(s: TaskId) -> Vec<(&'static str, Op)> {
    let patch = |d: TaskPatch| Op::TaskUpdate { id: s, d };
    let own = vec![
        (
            "task.update",
            patch(TaskPatch {
                title: Some("fix it".into()),
                ..Default::default()
            }),
        ),
        (
            "task.update",
            patch(TaskPatch {
                date: Some(None),
                ..Default::default()
            }),
        ),
        (
            "task.update",
            patch(TaskPatch {
                tags: Some(vec![Tag::new("work").unwrap()]),
                ..Default::default()
            }),
        ),
        (
            "task.done",
            Op::TaskDone {
                id: s,
                filled: false,
            },
        ),
        ("task.reopen", Op::TaskReopen { id: s }),
        ("task.drop", Op::TaskDrop { id: s }),
        ("task.hide", Op::TaskHide { id: s }),
        ("task.show", Op::TaskShow { id: s }),
        (
            "task.move",
            Op::TaskMove {
                id: s,
                d: TaskMove {
                    list: Some(None),
                    order: Some("b0".into()),
                    part_of: None,
                },
            },
        ),
        (
            "task.move",
            Op::TaskMove {
                id: id(30),
                d: TaskMove {
                    list: None,
                    order: None,
                    part_of: Some(Some(s)),
                },
            },
        ),
        (
            "task.describe",
            Op::TaskDescribe {
                id: s,
                d: Text {
                    body: Some("what it says".into()),
                },
            },
        ),
        (
            "task.log",
            Op::TaskLog {
                id: s,
                d: LogAdd::new(entry(), "a note"),
            },
        ),
        (
            "task.log.edit",
            Op::TaskLogEdit {
                id: s,
                d: LogEdit {
                    entry: entry(),
                    body: "another".into(),
                },
            },
        ),
        (
            "task.resolve",
            Op::TaskResolve {
                id: s,
                d: Resolve::new(entry()),
            },
        ),
        ("task.unresolve", Op::TaskUnresolve { id: s }),
        (
            "task.reopen.ask",
            Op::TaskReopenAsk {
                id: s,
                d: Resolve::new(entry()),
            },
        ),
        ("task.reopen.unask", Op::TaskReopenUnask { id: s }),
        (
            "task.owner",
            Op::TaskOwner {
                id: s,
                d: Handing::to(true),
            },
        ),
        (
            "task.owner.ask",
            Op::TaskOwnerAsk {
                id: s,
                d: Resolve::new(entry()),
            },
        ),
        ("task.owner.unask", Op::TaskOwnerUnask { id: s }),
    ];
    [own, on_its_steps(s), beside_it(s)].concat()
}

fn on_its_steps(s: TaskId) -> Vec<(&'static str, Op)> {
    let of_step = || StepRef { step: id(800) };
    vec![
        (
            "task.step.add",
            Op::StepAdd {
                id: s,
                d: step("later", 800),
            },
        ),
        (
            "task.step.done",
            Op::StepDone {
                id: s,
                d: of_step(),
            },
        ),
        (
            "task.step.undone",
            Op::StepUndone {
                id: s,
                d: of_step(),
            },
        ),
        (
            "task.step.said",
            Op::StepSaid {
                id: s,
                d: of_step(),
            },
        ),
        (
            "task.step.unsaid",
            Op::StepUnsaid {
                id: s,
                d: of_step(),
            },
        ),
        (
            "task.step.text",
            Op::StepText {
                id: s,
                d: StepText {
                    step: id(800),
                    text: "reworded".into(),
                },
            },
        ),
        (
            "task.step.remove",
            Op::StepRemove {
                id: s,
                d: of_step(),
            },
        ),
        (
            "task.step.reorder",
            Op::StepReorder {
                id: s,
                d: StepReorder {
                    step: id(800),
                    order: "b0".into(),
                },
            },
        ),
        (
            "task.step.drop",
            Op::StepDrop {
                id: s,
                d: StepDrop {
                    step: id(800),
                    why: "no".into(),
                    at: None,
                    by: None,
                    via: None,
                },
            },
        ),
        (
            "task.step.undrop",
            Op::StepUndrop {
                id: s,
                d: of_step(),
            },
        ),
        (
            "task.paged",
            Op::TaskPaged {
                id: s,
                d: Paged {
                    section: "Notes".into(),
                    change: PageChange::Written,
                },
            },
        ),
        (
            "task.record",
            Op::TaskRecord {
                id: s,
                d: RecordAdd {
                    record: id(801),
                    step: None,
                    kind: RecordKind::Pending,
                    title: "owed".into(),
                    url: None,
                    stage: RecordStage::Open,
                    why: None,
                    repo: None,
                    branch: None,
                    commit: None,
                    gone: false,
                    at: None,
                    by: None,
                    via: None,
                },
            },
        ),
        (
            "task.record.stage",
            Op::RecordStage {
                id: s,
                d: Restage {
                    record: id(801),
                    stage: RecordStage::Solved,
                    why: None,
                    branch: None,
                    commit: None,
                },
            },
        ),
        (
            "task.ref",
            Op::TaskRef {
                id: s,
                d: crate::event::Refer {
                    new: true,
                    ..crate::event::Refer::to(id(60))
                },
            },
        ),
        (
            "task.mark",
            Op::TaskMark {
                id: s,
                d: Mark {
                    target: entry(),
                    on: true,
                    at: None,
                    by: None,
                    via: None,
                },
            },
        ),
    ]
}

fn beside_it(s: TaskId) -> Vec<(&'static str, Op)> {
    let part = || {
        let mut d = TaskAdd::new("a part", "a1");
        d.part_of = Some(s);
        d
    };
    let next = {
        let mut d = TaskAdd::new("the next one", "a1");
        d.after = Some(s);
        d
    };
    vec![
        (
            "task.add",
            Op::TaskAdd {
                id: id(31),
                d: part(),
            },
        ),
        (
            "task.add",
            Op::TaskAdd {
                id: id(32),
                d: next,
            },
        ),
        ("doc.add", a_doc(40, |d| d.task_of = Some(s))),
        ("doc.add", a_doc(41, |d| d.said = Some(with_task(s)))),
        (
            "doc.said",
            Op::DocSaid {
                id: id(42),
                d: with_task(s),
            },
        ),
        (
            "relay.pass",
            Op::RelayPass {
                task: s,
                seen: at(5),
            },
        ),
        ("relay.show", Op::RelayShow { task: s }),
    ]
}

#[test]
fn every_operation_that_names_a_task_is_in_the_table_of_touches() {
    // task.delete leaves no copy to set apart; a_deleted_copy_* covers it.
    let listed: BTreeSet<&str> = touches(id(2)).iter().map(|(name, _)| *name).collect();
    let missed: Vec<&&str> = KNOWN_OPS
        .iter()
        .filter(|op| op.starts_with("task.") || op.starts_with("relay."))
        .filter(|op| **op != "task.delete" && !listed.contains(**op))
        .collect();

    assert!(missed.is_empty(), "{missed:?}");
    for (name, op) in touches(id(2)) {
        let said = serde_json::to_value(event(1, "dev_a", op)).unwrap();
        assert_eq!(said["op"], name);
    }
}

#[test]
fn any_write_on_the_copy_shown_inside_sets_it_apart_for_good() {
    for (name, op) in touches(id(2)) {
        if only_stands(&op) {
            continue;
        }
        let mut state = State::replay(&pair());
        let part = TaskAdd::new("order the parts", "a1");
        state.apply(&event(
            3,
            "dev_b",
            Op::TaskAdd {
                id: id(30),
                d: part,
            },
        ));
        assert_eq!(twin(&state, id(2)), Some(id(1)), "{name}");

        state.apply(&event(10, "dev_b", op.clone()));

        assert_eq!(twin(&state, id(2)), None, "{name}");
        assert_eq!(twin(&state, id(1)), Some(id(2)), "{name}");
        state.apply(&born(11, "dev_c", id(3), page("fix it")));
        assert_eq!(twin(&state, id(2)), None, "{name}, once a third came");
        assert_eq!(twin(&state, id(3)), Some(id(2)), "{name}");
    }
}

fn note(ms: i64, device: &str, task: TaskId, body: &str) -> Event {
    event(
        ms,
        device,
        Op::TaskLog {
            id: task,
            d: LogAdd::new(Ulid::from_parts(ms as u64, 7), body),
        },
    )
}

#[test]
fn a_touched_copy_shows_even_with_the_higher_id() {
    let mut events = pair();
    events.push(note(3, "dev_b", id(2), "mine"));

    let state = State::replay(&events);

    assert_eq!(twin(&state, id(1)), Some(id(2)));
    assert_eq!(twin(&state, id(2)), None);
}

#[test]
fn two_touched_copies_both_show() {
    let mut events = pair();
    events.push(note(3, "dev_a", id(1), "one"));
    events.push(note(4, "dev_b", id(2), "other"));

    let state = State::replay(&events);

    assert_eq!(twin(&state, id(1)), None);
    assert_eq!(twin(&state, id(2)), None);
}

#[test]
fn three_computers_make_one_task_and_one_shows() {
    let mut events = pair();
    events.push(born(3, "dev_c", id(3), page("fix it")));
    let state = State::replay(&events);
    assert_eq!(twin(&state, id(1)), None);
    assert_eq!(twin(&state, id(2)), Some(id(1)));
    assert_eq!(twin(&state, id(3)), Some(id(1)));
    assert_eq!(state.twins_of(id(1)), vec![id(2), id(3)]);

    events.push(note(4, "dev_c", id(3), "mine"));
    let state = State::replay(&events);
    assert_eq!(twin(&state, id(1)), Some(id(3)));
    assert_eq!(twin(&state, id(2)), Some(id(3)));
    assert_eq!(twin(&state, id(3)), None);

    events.push(note(5, "dev_b", id(2), "and mine"));
    let state = State::replay(&events);
    assert_eq!(twin(&state, id(2)), None);
    assert_eq!(twin(&state, id(3)), None);
    assert_eq!(
        twin(&state, id(1)),
        Some(id(2)),
        "the first of the touched ones"
    );
}

#[test]
fn what_the_computer_of_the_shown_one_made_again_stays_apart() {
    let births = [(1, "dev_a"), (2, "dev_b"), (3, "dev_a")];
    let births = births.map(|(n, device)| born(n as i64, device, id(n), page("fix it")));

    let state = State::replay(&births);

    assert_eq!(state.twins_of(id(1)), vec![id(2)]);
    assert_eq!(twin(&state, id(3)), None);
}

/// As a computer that shows the two closes or puts away one of them.
fn stood_alone(id: TaskId) -> [(&'static str, Op); 3] {
    [
        ("done", Op::TaskDone { id, filled: false }),
        ("dropped", Op::TaskDrop { id }),
        ("hidden", Op::TaskHide { id }),
    ]
}

fn carried_out(state: &mut State, ms: i64, ops: &[Op]) {
    for (ms, op) in (ms..).zip(ops) {
        state.apply(&event(ms, "dev_a", op.clone()));
    }
}

#[test]
fn a_task_kept_open_is_never_inside_one_closed_alone_nor_erased_with_it() {
    for (closed, kept) in [(id(1), id(2)), (id(2), id(1))] {
        for (name, op) in stood_alone(closed) {
            let mut state = State::replay(&pair());

            carried_out(&mut state, 10, &[op]);

            assert_eq!(twin(&state, kept), None, "{name}");
            assert!(!state.tasks[&kept].folded(), "{name}");
            assert_eq!(twin(&state, closed), None, "{name}");
            assert!(state.made_twice().is_empty(), "{name}");
            let gone = crate::task_docs::erased_with(&state, closed);
            assert_eq!(gone, [Op::TaskDelete { id: closed }], "{name}");
        }
    }
}

#[test]
fn what_is_done_to_the_one_shown_is_done_to_its_copy_and_taken_back_from_both() {
    let one = id(1);
    let how = |state: &State, id: TaskId| (state.tasks[&id].status, state.tasks[&id].hidden);
    let before = State::replay(&pair());
    for (name, ops) in [
        ("done", before.completing(one, now())),
        ("dropped", before.dropping(one)),
        ("hidden", before.putting_away(one, true)),
    ] {
        let mut state = before.clone();
        carried_out(&mut state, 10, &ops);
        assert_eq!(ops.len(), 2, "{name}");
        assert_eq!(how(&state, one), how(&state, id(2)), "{name}");
        assert_ne!(how(&state, one), how(&before, one), "{name}");
        assert_eq!(twin(&state, id(2)), Some(one), "{name}");

        let back = match name {
            "hidden" => state.putting_away(one, false),
            _ => state.reopening(one),
        };
        for back in [back, crate::inverse_all(&before, &ops).unwrap()] {
            let mut state = state.clone();
            carried_out(&mut state, 20, &back);
            assert_eq!(how(&state, one), how(&before, one), "{name}");
            assert_eq!(how(&state, id(2)), how(&before, one), "{name}");
            assert_eq!(twin(&state, id(2)), Some(one), "{name}");
        }
    }
}

fn daily() -> crate::model::Repeat {
    crate::model::Repeat::due(crate::model::Cadence {
        every: 1,
        unit: crate::model::Unit::Day,
    })
}

fn now() -> jiff::ZonedDateTime {
    at(1_000).in_tz("UTC").unwrap()
}

#[test]
fn closing_a_task_that_comes_back_leaves_one_next_turn_and_closes_its_copy_once() {
    let one = id(1);
    let mut state = State::replay(&pair());
    let day = DateSpec::all_day(jiff::civil::date(1969, 12, 28), "UTC");
    let comes_back = TaskPatch {
        date: Some(Some(day)),
        repeat: Some(Some(daily())),
        ..Default::default()
    };
    carried_out(
        &mut state,
        10,
        &[Op::TaskUpdate {
            id: one,
            d: comes_back,
        }],
    );
    assert_eq!(twin(&state, id(2)), Some(one));
    let owed = state.owed_since(one, now().date());
    assert!(!owed.is_empty());

    for ops in [
        state.completing(one, now()),
        state.covering(one, now(), &[]),
        state.covering(one, now(), &owed),
    ] {
        let closes = |op: &&Op| matches!(op, Op::TaskDone { id: which, .. } if *which == id(2));
        assert_eq!(ops.iter().filter(closes).count(), 1, "{ops:?}");
        let mut state = state.clone();
        carried_out(&mut state, 20, &ops);
        let open: Vec<_> = state.open_tasks().collect();
        assert_eq!(open.len(), 1, "{ops:?}");
        assert!(open[0].repeat.is_some());
        assert_eq!(twin(&state, id(2)), Some(one));
    }
}

#[test]
fn what_a_task_was_born_saying_is_told_as_the_caches_already_written_tell_it() {
    let day = |d| Some(DateSpec::all_day(jiff::civil::date(2027, 1, d), "UTC"));
    let mut d = page("fix it");
    d.date = day(2);
    d.deadline = day(3);
    d.reminders = day(1).into_iter().collect();
    d.priority = Some(crate::model::Priority::Unset);
    d.list = Some(id(5));
    d.tags = vec![Tag::new("work").unwrap()];
    d.repeat = Some(daily());
    d.after = Some(id(6));
    d.part_of = Some(id(7));
    d.for_person = true;

    assert_eq!(
        born_saying(&d),
        "de9f45c7e384c16e1cf2ec162e6bb141384c70d56306ac63f8d1a68aad1312b6",
        "the caches hold the old one: move SCHEMA in cache.rs, or copies stop pairing"
    );
}

/// As a computer that shows the two erases one of them.
fn erased_alone() -> Vec<Event> {
    let mut events = pair();
    events.push(event(10, "dev_a", Op::TaskDelete { id: id(1) }));
    events
}

/// As this one erases the only one it shows.
fn erased() -> Vec<Event> {
    let mut events = pair();
    let ops = crate::task_docs::erased_with(&State::replay(&events), id(1));
    events.extend((10..).zip(ops).map(|(ms, op)| event(ms, "dev_a", op)));
    events
}

#[test]
fn erasing_the_one_that_shows_takes_the_copy_inside_it_along() {
    let ops = crate::task_docs::erased_with(&State::replay(&pair()), id(1));
    assert_eq!(
        ops,
        [Op::TaskDelete { id: id(2) }, Op::TaskDelete { id: id(1) }]
    );

    let state = State::replay(&erased());

    assert!(state.tasks.is_empty());
    assert!(state.is_erased(id(1)) && state.is_erased(id(2)));
}

#[test]
fn erasing_one_leaves_the_other_when_somebody_had_written_on_it() {
    let mut events = pair();
    events.push(note(3, "dev_a", id(1), "mine"));
    events.push(note(4, "dev_b", id(2), "mine too"));

    let ops = crate::task_docs::erased_with(&State::replay(&events), id(1));

    assert_eq!(ops, [Op::TaskDelete { id: id(1) }]);
}

#[test]
fn a_copy_dated_after_its_erasure_by_a_clock_that_runs_ahead_does_not_come_back() {
    let mut events = erased();
    events[1] = born(50, "dev_b", id(2), page("fix it"));
    crate::store::in_order(&mut events);

    assert!(State::replay(&events).tasks.is_empty());
}

#[test]
fn a_copy_that_a_computer_showing_both_kept_when_it_erased_the_other_shows() {
    let state = State::replay(&erased_alone());

    assert_eq!(twin(&state, id(2)), None);
    assert!(!state.tasks[&id(2)].folded());
    assert_eq!(
        state.open_tasks().map(|one| one.id).collect::<Vec<_>>(),
        [id(2)]
    );
    assert!(state.made_twice().is_empty());
    assert_eq!(sourced::already(&state, PAGE), Some(id(2)));
}

#[test]
fn the_other_copies_pair_again_when_the_one_they_were_inside_of_is_erased_alone() {
    let mut events = erased_alone();
    events.push(born(11, "dev_c", id(3), page("fix it")));

    let state = State::replay(&events);

    assert_eq!(state.twins_of(id(2)), vec![id(3)]);
}

#[test]
fn one_kept_as_a_story_lets_its_erasure_go_and_the_copy_stays_inside_it() {
    let mut events = pair();
    events.push(event(
        3,
        "dev_a",
        Op::TaskUpdate {
            id: id(1),
            d: TaskPatch {
                read_as: Some(Some(crate::Reading::Story)),
                ..Default::default()
            },
        },
    ));
    events.push(event(10, "dev_a", Op::TaskDelete { id: id(1) }));

    let state = State::replay(&events);

    assert!(state.tasks.contains_key(&id(1)));
    assert_eq!(state.twins_of(id(2)), vec![id(1)]);
}

#[test]
fn the_page_answers_as_after_erasing_the_only_task_it_had() {
    let state = State::replay(&erased());

    let answer = sourced::already(&state, PAGE).unwrap();

    assert!(state.is_erased(answer));
}

#[test]
fn a_deleted_copy_leaves_nothing_of_itself_in_the_one_that_shows() {
    let mut state = State::replay(&pair());

    state.apply(&event(10, "dev_b", Op::TaskDelete { id: id(2) }));

    assert!(state.twins_of(id(1)).is_empty());
    assert!(state.copies().is_empty());
}

fn words(state: &State, task: TaskId) -> Vec<String> {
    let one = &state.tasks[&task];
    one.log.iter().map(|entry| entry.body.clone()).collect()
}

fn merged(logs: &[Vec<Event>]) -> State {
    let mut all = logs.concat();
    crate::store::in_order(&mut all);
    State::replay(&all)
}

#[test]
fn a_copy_sent_to_the_other_computer_and_touched_there_stands_once_both_meet() {
    let on_a = vec![born(1, "dev_a", id(2), page("fix it"))];
    let on_b = vec![
        born(2, "dev_b", id(1), page("fix it")),
        note(5, "dev_b", id(2), "written on b"),
        note(6, "dev_b", id(2), "and more"),
    ];

    let state = merged(&[on_a, on_b]);

    assert_eq!(twin(&state, id(2)), None);
    assert_eq!(twin(&state, id(1)), Some(id(2)));
    assert_eq!(words(&state, id(2)), ["written on b", "and more"]);
    assert_eq!(state.tasks[&id(1)].title, "fix it");
}

#[test]
fn a_write_from_an_assistants_own_folder_on_either_computer_keeps_the_copy() {
    for (computer, assistant, task, other) in [
        ("dev_a", "agent_on_a", id(1), id(2)),
        ("dev_b", "agent_on_b", id(2), id(1)),
    ] {
        let mut events = pair();
        events.push(event(
            3,
            assistant,
            Op::DeviceJoin {
                d: DeviceId(assistant.into()),
                k: Some(DeviceKind::Agent),
                p: None,
            },
        ));
        let mut said = note(4, assistant, task, "the assistant read it");
        said.via = Some("claude-code".into());
        events.push(said);

        let state = State::replay(&events);

        assert_eq!(twin(&state, task), None, "{computer}");
        assert_eq!(twin(&state, other), Some(task), "{computer}");
        assert_eq!(words(&state, task), ["the assistant read it"], "{computer}");
    }
}

#[test]
fn a_part_that_could_not_hang_from_the_copy_is_no_touch() {
    let mut events = pair();
    let mut d = TaskAdd::new("water the plants", "a1");
    d.repeat = Some(crate::model::Repeat::due(crate::model::Cadence {
        every: 1,
        unit: crate::model::Unit::Week,
    }));
    events.push(event(3, "dev_b", Op::TaskAdd { id: id(30), d }));
    events.push(event(
        4,
        "dev_b",
        Op::TaskMove {
            id: id(30),
            d: TaskMove {
                list: None,
                order: None,
                part_of: Some(Some(id(2))),
            },
        },
    ));

    let state = State::replay(&events);

    assert_eq!(state.tasks[&id(30)].part_of, None);
    assert_eq!(twin(&state, id(2)), Some(id(1)));
}

#[test]
fn a_page_dated_before_the_copy_it_is_of_keeps_it_apart_and_is_not_erased_with_the_other() {
    let next = {
        let mut d = TaskAdd::new("the next one", "a1");
        d.after = Some(id(2));
        Op::TaskAdd { id: id(32), d }
    };
    for (name, op) in [
        ("its words", a_doc(40, |d| d.task_of = Some(id(2)))),
        (
            "put away with it",
            a_doc(41, |d| d.said = Some(with_task(id(2)))),
        ),
        ("the next one", next),
    ] {
        let mut events = pair();
        events[1] = born(10, "dev_b", id(2), page("fix it"));
        events.insert(1, event(5, "dev_a", op));

        let state = State::replay(&events);

        assert_eq!(twin(&state, id(2)), None, "{name}");
        assert_eq!(twin(&state, id(1)), Some(id(2)), "{name}");
    }
}

#[test]
fn a_page_of_a_step_of_the_copy_keeps_it_apart_whenever_it_was_dated() {
    let first = born_with_steps(1, "dev_a", id(1), Some(id(70)), &["read"]);
    let second = born_with_steps(10, "dev_b", id(2), Some(id(71)), &["read"]);
    let Op::StepAdd { d, .. } = &second[1].op else {
        panic!("a step");
    };
    let step = d.step;
    for when in [5, 20] {
        let mut events = [first.clone(), second.clone()].concat();
        let page = a_doc(40, |d| d.step_of = Some(step));
        events.push(event(when, "dev_a", page));
        crate::store::in_order(&mut events);

        let state = State::replay(&events);

        assert_eq!(twin(&state, id(2)), None, "at {when}");
        assert_eq!(twin(&state, id(1)), Some(id(2)), "at {when}");
    }
}

#[test]
fn a_birth_said_again_does_not_undo_a_touch() {
    let mut events = pair();
    events.push(note(3, "dev_b", id(2), "mine"));
    events.push(born(4, "dev_b", id(2), page("fix it")));

    let state = State::replay(&events);

    assert_eq!(twin(&state, id(2)), None);
}

#[test]
fn what_is_refused_to_an_assistant_is_no_touch() {
    let mut events = pair();
    events.push(event(
        3,
        "agent_on_a",
        Op::DeviceJoin {
            d: DeviceId("agent_on_a".into()),
            k: Some(DeviceKind::Agent),
            p: None,
        },
    ));
    events.push(event(4, "agent_on_a", Op::TaskDelete { id: id(2) }));

    let state = State::replay(&events);

    assert_eq!(twin(&state, id(2)), Some(id(1)));
}

#[test]
fn what_date_a_write_says_of_itself_does_not_change_the_outcome() {
    for said in [at(0), at(1_000_000_000_000)] {
        let mut events = pair();
        let mut word = Resolve::new(entry());
        word.at = Some(said);
        events.push(event(3, "dev_b", Op::TaskResolve { id: id(2), d: word }));
        events.push(event(
            4,
            "dev_a",
            Op::TaskRecord {
                id: id(1),
                d: RecordAdd {
                    record: id(801),
                    step: None,
                    kind: RecordKind::Pending,
                    title: "owed".into(),
                    url: None,
                    stage: RecordStage::Open,
                    why: None,
                    repo: None,
                    branch: None,
                    commit: None,
                    gone: false,
                    at: Some(said),
                    by: None,
                    via: None,
                },
            },
        ));

        let state = State::replay(&events);

        assert_eq!(state.tasks.len(), 2, "{said}");
        assert_eq!(twin(&state, id(1)), None, "{said}");
        assert_eq!(twin(&state, id(2)), None, "{said}");
        assert!(state.tasks[&id(2)].resolved.is_some(), "{said}");
        assert_eq!(state.tasks[&id(1)].records.len(), 1, "{said}");
    }
}

struct Dice(u64);

impl Dice {
    fn under(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }
}

struct Told {
    events: Vec<Event>,
    touched: BTreeSet<TaskId>,
    made: BTreeMap<TaskId, (u64, u64, u64)>,
    deleted: BTreeSet<TaskId>,
    closed: BTreeSet<TaskId>,
}

fn a_history(seed: u64) -> Told {
    let mut dice = Dice(seed);
    let devices = 2 + dice.under(2);
    let mut told = Told {
        events: Vec::new(),
        touched: BTreeSet::new(),
        made: BTreeMap::new(),
        deleted: BTreeSet::new(),
        closed: BTreeSet::new(),
    };
    let mut births = Vec::new();
    for which in 0..3 {
        for device in 0..devices {
            let times = [0, 1, 1, 2][dice.under(4) as usize];
            for _ in 0..times {
                births.push((which, device, dice.under(3).min(1)));
            }
        }
    }
    let mut ms = 0;
    let mut live: Vec<TaskId> = Vec::new();
    while !births.is_empty() || (!live.is_empty() && dice.under(5) > 0) {
        ms += 1;
        if !births.is_empty() && (live.is_empty() || dice.under(2) == 0) {
            let (which, device, title) = births.remove(dice.under(births.len() as u64) as usize);
            let task = Ulid::from_parts(dice.under(1_000_000), u128::from(ms as u64));
            let mut d = page(&format!("title {title}"));
            d.source = Some(format!("https://example.com/issues/{which}"));
            told.events
                .push(born(ms, &format!("dev_{device}"), task, d));
            told.made.insert(task, (which, device, title));
            live.push(task);
            continue;
        }
        let task = live[dice.under(live.len() as u64) as usize];
        let device = format!("dev_{}", dice.under(devices));
        let op = match dice.under(5) {
            0 => {
                live.retain(|one| *one != task);
                told.deleted.insert(task);
                Op::TaskDelete { id: task }
            }
            1 if told.closed.remove(&task) => Op::TaskReopen { id: task },
            1 => {
                told.closed.insert(task);
                Op::TaskDone {
                    id: task,
                    filled: false,
                }
            }
            _ => {
                told.touched.insert(task);
                note(ms, &device, task, "w").op
            }
        };
        told.events.push(event(ms, &device, op));
    }
    told
}

fn shown_in(state: &State) -> BTreeMap<TaskId, Option<TaskId>> {
    state
        .tasks
        .values()
        .map(|task| (task.id, task.twin_of))
        .collect()
}

fn check(told: &Told, state: &State, seed: u64) {
    let alive: Vec<TaskId> = told
        .made
        .keys()
        .filter(|one| !told.deleted.contains(one))
        .copied()
        .collect();
    assert_eq!(state.tasks.len(), alive.len(), "seed {seed}");
    for one in &alive {
        let (page, device, title) = told.made[one];
        let alike: Vec<TaskId> = alive
            .iter()
            .filter(|other| (told.made[other].0, told.made[other].2) == (page, title))
            .filter(|other| told.closed.contains(other) == told.closed.contains(one))
            .copied()
            .collect();
        let shown = alike
            .iter()
            .min_by_key(|other| (!told.touched.contains(other), **other))
            .unwrap();
        let hidden = !told.touched.contains(one) && told.made[shown].1 != device;
        if told.touched.contains(one) {
            assert_eq!(
                twin(state, *one),
                None,
                "seed {seed}: a touched one is hidden"
            );
        }
        assert_eq!(twin(state, *one).is_some(), hidden, "seed {seed}");
        if let Some(inside) = twin(state, *one) {
            assert_eq!(twin(state, inside), None, "seed {seed}");
            let (p, d, t) = told.made[&inside];
            assert_eq!((p, t), (page, title), "seed {seed}");
            assert_ne!(d, device, "seed {seed}");
        }
    }
}

#[test]
fn every_computer_tells_the_same_however_the_history_reached_it() {
    let mut paired = 0;
    for seed in 0..400 {
        let told = a_history(seed);
        let whole = State::replay(&told.events);
        check(&told, &whole, seed);
        paired += whole.copies().len();
        let mut dice = Dice(seed ^ 0x5eed);

        let cut = dice.under(told.events.len() as u64 + 1) as usize;
        let mut resumed = State::replay(&told.events[..cut]);
        for task in resumed.tasks.values_mut() {
            task.twin_of = None;
        }
        resumed.pair_all();
        for one in &told.events[cut..] {
            resumed.apply(one);
        }
        assert_eq!(
            shown_in(&resumed),
            shown_in(&whole),
            "seed {seed}, cut {cut}"
        );

        let mut shuffled = told.events.clone();
        for last in (1..shuffled.len()).rev() {
            shuffled.swap(last, dice.under(last as u64 + 1) as usize);
        }
        crate::store::in_order(&mut shuffled);
        let arrived = State::replay(&shuffled);
        assert_eq!(shown_in(&arrived), shown_in(&whole), "seed {seed}");
    }
    assert!(paired > 100, "the histories pair too little to prove much");
}

#[test]
fn a_state_from_the_cache_and_one_grown_from_it_pair_as_the_whole_replay() {
    let tmp = tempfile::tempdir().unwrap();
    let store_root = tmp.path().join("store");
    let cache_dir = tmp.path().join("cache");
    let mut a = Store::open(&store_root, DeviceId("dev_a".into()))
        .unwrap()
        .speaking_through(Some(VIA.into()));
    let mut b = Store::open(&store_root, DeviceId("dev_b".into()))
        .unwrap()
        .speaking_through(Some(VIA.into()));
    a.append(Op::TaskAdd {
        id: id(1),
        d: page("fix it"),
    })
    .unwrap();
    b.append(Op::TaskAdd {
        id: id(2),
        d: page("fix it"),
    })
    .unwrap();
    let as_the_log_says = |step: &str, expected: [(TaskId, Option<TaskId>); 2]| {
        let whole = State::replay(&crate::store::read_all(&store_root).unwrap());
        let grown = project(&store_root, &cache_dir).unwrap();
        let again = project(&store_root, &cache_dir).unwrap();
        for (task, inside) in expected {
            assert_eq!(
                whole.tasks.get(&task).and_then(|one| one.twin_of),
                inside,
                "{step}"
            );
        }
        assert_eq!(shown_in(&grown), shown_in(&whole), "{step}, grown");
        assert_eq!(shown_in(&again), shown_in(&whole), "{step}, read back");
        let cache = Cache::open(&cache_dir).unwrap().expect("a cache opens");
        let print = crate::cache::fingerprint(&store_root);
        let held = cache.load(&print, true).expect("the cache is current");
        assert_eq!(shown_in(&held), shown_in(&whole), "{step}, loaded");
        assert_eq!(held.copies(), whole.copies(), "{step}");
        assert!(
            matches!(
                audit(&store_root, &cache_dir).unwrap(),
                Audit::Agrees { .. }
            ),
            "{step}"
        );
    };

    as_the_log_says("built whole", [(id(1), None), (id(2), Some(id(1)))]);
    b.append(Op::TaskLog {
        id: id(2),
        d: LogAdd::new(entry(), "mine"),
    })
    .unwrap();
    as_the_log_says("the copy touched", [(id(1), Some(id(2))), (id(2), None)]);
    let mut c = Store::open(&store_root, DeviceId("dev_c".into()))
        .unwrap()
        .speaking_through(Some(VIA.into()));
    c.append(Op::TaskAdd {
        id: id(3),
        d: page("fix it"),
    })
    .unwrap();
    as_the_log_says("a copy more", [(id(2), None), (id(3), Some(id(2)))]);
    a.append(Op::TaskDelete { id: id(2) }).unwrap();
    as_the_log_says(
        "the shown one deleted",
        [(id(1), None), (id(3), Some(id(1)))],
    );
    c.append(Op::TaskLog {
        id: id(3),
        d: LogAdd::new(entry(), "mine"),
    })
    .unwrap();
    as_the_log_says(
        "the copy of the rest touched",
        [(id(1), Some(id(3))), (id(3), None)],
    );
}

#[test]
fn a_write_on_the_shown_one_leaves_the_cache_as_the_log_says() {
    let tmp = tempfile::tempdir().unwrap();
    let (store_root, cache_dir) = (tmp.path().join("store"), tmp.path().join("cache"));
    let open = |device: &str| {
        Store::open(&store_root, DeviceId(device.into()))
            .unwrap()
            .speaking_through(Some(VIA.into()))
    };
    for (device, task) in [("dev_a", id(1)), ("dev_b", id(2))] {
        let d = page("fix it");
        open(device).append(Op::TaskAdd { id: task, d }).unwrap();
    }
    project(&store_root, &cache_dir).unwrap();
    let agrees = || {
        matches!(
            audit(&store_root, &cache_dir).unwrap(),
            Audit::Agrees { .. }
        )
    };

    for op in [
        Op::TaskLog {
            id: id(1),
            d: LogAdd::new(entry(), "seen"),
        },
        Op::TaskDrop { id: id(1) },
        Op::TaskDrop { id: id(2) },
        Op::TaskReopen { id: id(2) },
        Op::TaskDelete { id: id(1) },
    ] {
        open("dev_a").append(op.clone()).unwrap();
        project(&store_root, &cache_dir).unwrap();
        assert!(agrees(), "{op:?}");
    }
}

#[test]
fn a_second_copy_that_arrives_after_the_cache_was_built_is_paired() {
    let tmp = tempfile::tempdir().unwrap();
    let store_root = tmp.path().join("store");
    let cache_dir = tmp.path().join("cache");
    let open = |device: &str| {
        Store::open(&store_root, DeviceId(device.into()))
            .unwrap()
            .speaking_through(Some(VIA.into()))
    };
    let mut a = open("dev_a");
    let mut b = open("dev_b");
    b.append(Op::TaskAdd {
        id: id(9),
        d: TaskAdd::new("something else", "a0"),
    })
    .unwrap();
    a.append(Op::TaskAdd {
        id: id(1),
        d: page("fix it"),
    })
    .unwrap();
    project(&store_root, &cache_dir).unwrap();

    b.append(Op::TaskAdd {
        id: id(2),
        d: page("fix it"),
    })
    .unwrap();

    let grown = project(&store_root, &cache_dir).unwrap();
    assert_eq!(twin(&grown, id(2)), Some(id(1)));
    assert!(matches!(
        audit(&store_root, &cache_dir).unwrap(),
        Audit::Agrees { .. }
    ));
}

#[test]
fn a_part_hung_on_the_copy_after_the_cache_was_built_keeps_it_apart_on_the_next_reading() {
    let tmp = tempfile::tempdir().unwrap();
    let store_root = tmp.path().join("store");
    let cache_dir = tmp.path().join("cache");
    let open = |device: &str| {
        Store::open(&store_root, DeviceId(device.into()))
            .unwrap()
            .speaking_through(Some(VIA.into()))
    };
    let (mut a, mut b) = (open("dev_a"), open("dev_b"));
    for (store, task) in [(&mut a, id(1)), (&mut b, id(2))] {
        store
            .append(Op::TaskAdd {
                id: task,
                d: page("fix it"),
            })
            .unwrap();
    }
    project(&store_root, &cache_dir).unwrap();

    let mut part = TaskAdd::new("a part", "a1");
    part.part_of = Some(id(2));
    b.append(Op::TaskAdd { id: id(3), d: part }).unwrap();
    project(&store_root, &cache_dir).unwrap();

    let again = project(&store_root, &cache_dir).unwrap();
    assert_eq!(twin(&again, id(2)), None);
    assert_eq!(twin(&again, id(1)), Some(id(2)));
    assert!(matches!(
        audit(&store_root, &cache_dir).unwrap(),
        Audit::Agrees { .. }
    ));
}
