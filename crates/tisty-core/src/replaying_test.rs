use proptest::prelude::*;
use ulid::Ulid;

use super::*;
use crate::event::{
    Body, DeviceId, DeviceKind, LogAdd, LogEdit, Mark, Op, PageChange, Paged, RecordAdd, Resolve,
    Restage, StepAdd, StepDrop, StepRef, StepReorder, StepText, TaskAdd, TaskMove, TaskPatch,
};
use crate::model::{RETALLIED, Reading, RecordKind, RecordStage, StepId, TaskId};

const PERSON: &str = "dev_a";
const ELSEWHERE: &str = "dev_b";
const AGENT: &str = "dev_agent";

fn ulid(kind: u64, n: u64) -> Ulid {
    Ulid::from_parts(kind, u128::from(n))
}

fn event(second: i64, device: &str, op: Op) -> Event {
    let at = jiff::Timestamp::from_second(1_770_000_000 + second).unwrap();
    Event::new(DeviceId(device.into()), at, op)
}

fn one_by_one(events: &[Event]) -> State {
    let mut state = State::default();
    for event in events {
        state.apply(event);
    }
    state
}

fn joined() -> Vec<Event> {
    let join = |d: &str, k| Op::DeviceJoin {
        d: DeviceId(d.into()),
        k,
        p: None,
    };
    vec![
        event(0, PERSON, join(PERSON, None)),
        event(0, ELSEWHERE, join(ELSEWHERE, None)),
        event(0, AGENT, join(AGENT, Some(DeviceKind::Agent))),
    ]
}

fn words() -> impl Strategy<Value = String> {
    prop_oneof![
        Just(String::new()),
        Just("short".to_owned()),
        Just("word ".repeat(12)),
        Just("word ".repeat(40)),
        Just("word ".repeat(120)),
        (0..4u8).prop_map(|n| format!("See [it](https://example.com/{n}) and [on](#step)")),
    ]
}

fn task() -> impl Strategy<Value = TaskId> + Clone {
    (1..5u64).prop_map(|n| ulid(1, n))
}

fn step() -> impl Strategy<Value = StepId> + Clone {
    (1..12u64).prop_map(|n| ulid(2, n))
}

fn born() -> impl Strategy<Value = Op> {
    (task(), any::<bool>(), proptest::option::of(task())).prop_map(|(id, same, part_of)| {
        let mut d = TaskAdd::new("Fix it", "a0");
        d.source = same.then(|| "https://example.com/issues/a".to_owned());
        d.part_of = part_of;
        Op::TaskAdd { id, d }
    })
}

fn written() -> impl Strategy<Value = Op> {
    let note = || (1..10u64).prop_map(|n| ulid(3, n));
    prop_oneof![
        (task(), note(), words(), proptest::option::of(step())).prop_map(
            |(id, entry, body, on)| {
                Op::TaskLog {
                    id,
                    d: LogAdd::new(entry, body).on_step(on),
                }
            }
        ),
        (task(), note(), words()).prop_map(|(id, entry, body)| Op::TaskLogEdit {
            id,
            d: LogEdit { entry, body },
        }),
        (task(), proptest::option::of(words())).prop_map(|(id, body)| Op::TaskDescribe {
            id,
            d: Body { body },
        }),
    ]
}

fn planned() -> impl Strategy<Value = Op> {
    let on = || (task(), step());
    let order = || (0..9u8).prop_map(|n| format!("a{n}"));
    prop_oneof![
        4 => (on(), order()).prop_map(|((id, step), order)| Op::StepAdd {
            id,
            d: StepAdd { step, text: "Call them".into(), order },
        }),
        2 => on().prop_map(|(id, step)| Op::StepDone { id, d: StepRef { step } }),
        1 => on().prop_map(|(id, step)| Op::StepUndone { id, d: StepRef { step } }),
        1 => on().prop_map(|(id, step)| Op::StepSaid { id, d: StepRef { step } }),
        1 => on().prop_map(|(id, step)| Op::StepUnsaid { id, d: StepRef { step } }),
        1 => on().prop_map(|(id, step)| Op::StepRemove { id, d: StepRef { step } }),
        1 => on().prop_map(|(id, step)| Op::StepDrop { id, d: StepDrop::new(step, "no") }),
        1 => on().prop_map(|(id, step)| Op::StepUndrop { id, d: StepRef { step } }),
        1 => on().prop_map(|(id, step)| Op::StepText {
            id,
            d: StepText { step, text: "Write to them".into() },
        }),
        1 => (on(), order()).prop_map(|((id, step), order)| Op::StepReorder {
            id,
            d: StepReorder { step, order },
        }),
        1 => on().prop_map(|(id, step)| Op::TaskPaged {
            id,
            d: Paged { section: crate::paged::step_section(step), change: PageChange::Written },
        }),
    ]
}

fn noted_down() -> impl Strategy<Value = Op> {
    let record = || (1..5u64).prop_map(|n| ulid(4, n));
    let stage = || {
        proptest::sample::select(vec![
            RecordStage::Open,
            RecordStage::Merged,
            RecordStage::Solved,
        ])
    };
    prop_oneof![
        (task(), record(), stage(), any::<bool>()).prop_map(|(id, record, stage, gone)| {
            Op::TaskRecord {
                id,
                d: RecordAdd {
                    record,
                    step: None,
                    kind: RecordKind::Pr,
                    title: "Fix it".into(),
                    url: None,
                    stage,
                    why: None,
                    repo: None,
                    branch: None,
                    commit: None,
                    gone,
                    at: None,
                    by: None,
                    via: None,
                },
            }
        }),
        (task(), record(), stage()).prop_map(|(id, record, stage)| Op::RecordStage {
            id,
            d: Restage {
                record,
                stage,
                why: None,
                branch: None,
                commit: None,
            },
        }),
        (task(), step(), any::<bool>()).prop_map(|(id, step, on)| Op::TaskMark {
            id,
            d: Mark::new(step, on),
        }),
    ]
}

fn settled() -> impl Strategy<Value = Op> {
    let read_as = || {
        proptest::option::of(proptest::sample::select(vec![
            Reading::Story,
            Reading::Trace,
        ]))
    };
    prop_oneof![
        3 => (task(), any::<bool>()).prop_map(|(id, filled)| Op::TaskDone { id, filled }),
        3 => task().prop_map(|id| Op::TaskReopen { id }),
        1 => task().prop_map(|id| Op::TaskDrop { id }),
        1 => task().prop_map(|id| Op::TaskHide { id }),
        1 => task().prop_map(|id| Op::TaskShow { id }),
        1 => task().prop_map(|id| Op::TaskDelete { id }),
        1 => task().prop_map(|id| Op::TaskResolve { id, d: Resolve::new(ulid(3, 1)) }),
        1 => task().prop_map(|id| Op::TaskUnresolve { id }),
        2 => (task(), read_as()).prop_map(|(id, read_as)| Op::TaskUpdate {
            id,
            d: TaskPatch { read_as: Some(read_as), ..TaskPatch::default() },
        }),
        2 => (task(), proptest::option::of(task())).prop_map(|(id, whole)| Op::TaskMove {
            id,
            d: TaskMove { part_of: Some(whole), ..TaskMove::default() },
        }),
    ]
}

fn history() -> impl Strategy<Value = Vec<Event>> {
    let op =
        prop_oneof![1 => born(), 4 => written(), 4 => planned(), 1 => noted_down(), 2 => settled()];
    let who = proptest::sample::select(vec![PERSON, PERSON, ELSEWHERE, AGENT]);
    let one = (op, who, 0..1200i64, any::<bool>(), 0..10u8);
    (
        proptest::collection::vec(born(), 1..4),
        proptest::collection::vec(one, 0..120),
    )
        .prop_map(|(first, rest)| {
            let mut all = joined();
            all.extend(first.into_iter().enumerate().map(|(n, op)| {
                let who = [PERSON, ELSEWHERE, AGENT][n % 3];
                let mut born = event(1, who, op);
                born.via = (who != AGENT).then(|| "plugin:feeds".to_owned());
                born
            }));
            let mut second = 1;
            for (op, who, apart, plugin, undo) in rest {
                second += apart;
                let mut one = event(second, who, op);
                one.via = (plugin && who != AGENT).then(|| "plugin:feeds".to_owned());
                one.undo = undo == 0;
                all.push(one);
            }
            all
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn a_history_read_at_once_lands_where_reading_it_one_by_one_does(events in history()) {
        let (whole, slow) = crate::witness::hushed(|| (State::replay(&events), one_by_one(&events)));

        for (id, task) in &slow.tasks {
            prop_assert_eq!(&whole.tasks[id].volume, &task.volume);
        }
        prop_assert_eq!(whole, slow);
    }
}

fn a_task_with(notes: u64) -> Vec<Event> {
    let id = ulid(1, 1);
    let mut all = joined();
    all.push(event(
        1,
        PERSON,
        Op::TaskAdd {
            id,
            d: TaskAdd::new("Fix it", "a0"),
        },
    ));
    all.extend((0..notes).map(|n| {
        let d = LogAdd::new(ulid(3, n), "Called them, and they open at nine every day.");
        event(2 + n as i64, PERSON, Op::TaskLog { id, d })
    }));
    all
}

#[test]
fn a_task_is_counted_as_often_whether_it_holds_few_notes_or_many() {
    let counted = |notes| {
        let events = a_task_with(notes);
        RETALLIED.set(0);
        let state = State::replay(&events);
        assert_eq!(
            state.tasks[&ulid(1, 1)].journal_count(),
            usize::try_from(notes).unwrap()
        );
        RETALLIED.get()
    };

    assert_eq!(counted(10), counted(1_000));
}

#[test]
fn what_is_written_after_a_history_was_read_is_counted_at_once() {
    let mut state = State::replay(&a_task_with(3));
    let id = ulid(1, 1);

    let d = LogAdd::new(ulid(3, 9), "One more, written once it was all read.");
    state.apply(&event(99, PERSON, Op::TaskLog { id, d }));

    assert!(state.has_bodies());
    assert_eq!(state.tasks[&id].journal_count(), 4);
}
