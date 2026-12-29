use super::*;
use crate::event::{DeviceKind, KNOWN_OPS, RecordAdd, StepAdd, StepRef, TaskAdd};
use crate::model::{LogId, RecordStage, StepStage};
use crate::references::{Origin, gathered};
use crate::undo::inverse_all;
use jiff::Timestamp;

const ME: &str = "dev_me";
const OTHER: &str = "dev_other";
const AGENT: &str = "dev_agent";
const WEB: &str = "https://example.com/spec";

fn device(name: &str) -> DeviceId {
    DeviceId(name.into())
}

fn stamp(seconds: i64) -> Timestamp {
    Timestamp::from_second(crate::door::AGENTS_WIDER_FROM.as_second() + seconds).unwrap()
}

fn event(who: &str, seconds: i64, op: Op) -> Event {
    Event::new(device(who), stamp(seconds), op)
}

#[derive(Clone)]
struct Log {
    events: Vec<Event>,
    clock: i64,
}

impl Log {
    fn new() -> Self {
        let mut log = Self {
            events: Vec::new(),
            clock: 0,
        };
        log.say(
            AGENT,
            Op::DeviceJoin {
                d: device(AGENT),
                k: Some(DeviceKind::Agent),
                p: None,
            },
        );
        log
    }

    fn say(&mut self, who: &str, op: Op) {
        self.clock += 1;
        self.events.push(event(who, self.clock, op));
    }

    fn all(&mut self, who: &str, ops: Vec<Op>) {
        for op in ops {
            self.say(who, op);
        }
    }

    fn state(&self) -> State {
        State::replay(&self.events)
    }

    fn task(&mut self, who: &str) -> TaskId {
        let id = Ulid::generate();
        self.say(
            who,
            Op::TaskAdd {
                id,
                d: TaskAdd::new("ship it", "a0"),
            },
        );
        id
    }

    fn step(&mut self, task: TaskId) -> StepId {
        let step = Ulid::generate();
        self.say(
            ME,
            Op::StepAdd {
                id: task,
                d: StepAdd {
                    step,
                    text: "write it".into(),
                    order: format!("a{}", self.clock),
                },
            },
        );
        step
    }

    fn put(&mut self, who: &str, task: TaskId, asked: Asked) -> RefId {
        let (id, ops) = placed(put(&self.state(), task, asked, &device(who)));
        self.all(who, ops);
        id
    }

    fn remove(&mut self, who: &str, task: TaskId, reference: RefId) {
        let ops = remove(&self.state(), task, reference, &device(who)).unwrap();
        self.all(who, ops);
    }
}

fn placed(said: Result<Placed, Refused>) -> (RefId, Vec<Op>) {
    match said.unwrap() {
        Placed::Put { reference, ops, .. } => (reference, ops),
        Placed::Recorded(id) => panic!("kept as record {id}"),
    }
}

fn to(target: &str) -> Asked {
    Asked {
        target: Some(target.into()),
        ..Asked::default()
    }
}

fn titled(target: &str, title: &str) -> Asked {
    Asked {
        title: Some(title.into()),
        ..to(target)
    }
}

fn a_session() -> Asked {
    Asked {
        agent: Some("claude-code".into()),
        session: Some("3f2b8c1a-9d4e-4f6a-b1c2-0a9b8c7d6e5f".into()),
        ..Asked::default()
    }
}

fn notes_of(state: &State, task: TaskId) -> Vec<LogEntry> {
    let held = &state.tasks[&task];
    held.log.iter().filter(|one| one.backing).cloned().collect()
}

fn targets_in(state: &State, task: TaskId) -> Vec<String> {
    gathered(state, None, &state.tasks[&task])
        .into_iter()
        .filter_map(|one| one.target)
        .collect()
}

#[test]
fn the_operation_is_known_and_an_older_build_may_skip_it() {
    let op = Op::TaskRef {
        id: Ulid::generate(),
        d: Refer::off(Ulid::generate()),
    };
    assert!(op.is_optional());
    assert!(KNOWN_OPS.contains(&"task.ref"));
}

const FROZEN: &str = r#"{"v":20,"ts":"2026-12-01T10:00:00Z","by":"dev_me","op":"task.ref","opt":true,"id":"01JE0000000000000000000001","d":{"reference":"01JE0000000000000000000002","new":true,"step":"01JE0000000000000000000003","kind":"session","target":"https://example.com/run/7","title":"nightly","repo":"github.com/owner/repo","branch":"feat/x","commit":"0123456789abcdef0123456789abcdef01234567","agent":"claude-code","session":"3f2b8c1a-9d4e-4f6a-b1c2-0a9b8c7d6e5f","computer":"dev_box","notes":["01JE0000000000000000000004"],"at":"2026-11-30T09:00:00Z","by":"dev_first","via":"codex"}}"#;

fn with_the_task(line: &str) -> State {
    let id: TaskId = "01JE0000000000000000000001".parse().unwrap();
    let added = event(
        ME,
        0,
        Op::TaskAdd {
            id,
            d: TaskAdd::new("ship it", "a0"),
        },
    );
    State::replay(&[added, serde_json::from_str(line).unwrap()])
}

fn the_one(state: &State) -> &Reference {
    &state.tasks.values().next().unwrap().referred[0]
}

#[test]
fn a_line_written_today_is_read_with_every_field() {
    let state = with_the_task(FROZEN);
    let held = the_one(&state);

    assert_eq!(held.id.to_string(), "01JE0000000000000000000002");
    assert_eq!(
        held.step.map(|one| one.to_string()).as_deref(),
        Some("01JE0000000000000000000003")
    );
    assert_eq!(held.kind, "session");
    assert_eq!(held.target.as_deref(), Some("https://example.com/run/7"));
    assert_eq!(held.title.as_deref(), Some("nightly"));
    assert_eq!(held.repo.as_deref(), Some("github.com/owner/repo"));
    assert_eq!(held.branch.as_deref(), Some("feat/x"));
    assert_eq!(
        held.commit.as_deref(),
        Some("0123456789abcdef0123456789abcdef01234567")
    );
    assert!(held.session_id().is_some());
    assert_eq!(held.computer, Some(device("dev_box")));
    assert_eq!(
        held.notes.iter().map(Ulid::to_string).collect::<Vec<_>>(),
        ["01JE0000000000000000000004"]
    );
    assert_eq!(held.at.to_string(), "2026-11-30T09:00:00Z");
    assert_eq!(held.by, device("dev_first"));
    assert_eq!(held.via.as_deref(), Some("codex"));
}

#[test]
fn a_line_with_unknown_fields_and_an_unknown_kind_is_still_read() {
    let line = FROZEN
        .replace(r#""kind":"session""#, r#""kind":"hologram","colour":"red""#)
        .replace(r#""v":20,"#, r#""v":20,"later":{"a":1},"#);

    let state = with_the_task(&line);

    assert_eq!(the_one(&state).kind, "hologram");
    assert_eq!(the_one(&state).title.as_deref(), Some("nightly"));
}

#[test]
fn a_session_that_does_not_read_as_one_is_listed_without_it() {
    let line = FROZEN.replace(
        "3f2b8c1a-9d4e-4f6a-b1c2-0a9b8c7d6e5f",
        "--dangerous; rm -rf",
    );

    let state = with_the_task(&line);
    let task = state.tasks.values().next().unwrap();
    let all = gathered(&state, None, task);

    assert_eq!(all.len(), 1);
    assert_eq!(all[0].session, None);
    assert_eq!(all[0].agent.as_deref(), Some("claude-code"));
}

fn as_an_older_build(mut state: State) -> State {
    for task in state.tasks.values_mut() {
        task.referred.clear();
        task.log.iter_mut().for_each(|one| one.backing = false);
        task.volume.journal = 0;
    }
    state.heard.clear();
    state
}

#[test]
fn a_build_that_skips_references_reaches_the_same_state() {
    let mut log = Log::new();
    let task = log.task(ME);
    let step = log.step(task);
    let own = log.task(AGENT);
    log.say(
        ME,
        Op::TaskLog {
            id: task,
            d: LogAdd::new(Ulid::generate(), "asked accounting"),
        },
    );
    let kept = log.put(ME, task, titled(WEB, "the spec"));
    let on_step = Asked {
        step: Some(step),
        ..to("https://example.com/step")
    };
    log.put(AGENT, task, on_step);
    log.say(
        AGENT,
        Op::TaskLog {
            id: task,
            d: LogAdd::new(Ulid::generate(), "read it"),
        },
    );
    log.say(
        ME,
        Op::StepDone {
            id: task,
            d: StepRef { step },
        },
    );
    log.put(ME, own, a_session());
    log.say(AGENT, Op::TaskDrop { id: own });
    log.say(
        ME,
        Op::TaskDone {
            id: task,
            filled: false,
        },
    );
    log.put(AGENT, task, to("https://example.com/after"));
    log.remove(ME, task, kept);
    log.say(ME, Op::TaskReopen { id: task });

    let without: Vec<Event> = log
        .events
        .iter()
        .filter(|one| !matches!(one.op, Op::TaskRef { .. }))
        .cloned()
        .collect();
    let new = log.state();

    assert!(new.tasks[&own].is_dropped(), "the agent took its task back");
    assert!(!new.tasks[&task].referred.is_empty());
    assert_eq!(
        as_an_older_build(new),
        as_an_older_build(State::replay(&without))
    );
}

fn two_offline(log: &Log, first: (&str, Vec<Op>), second: (&str, Vec<Op>)) -> (State, State) {
    let merged = |one: &(&str, Vec<Op>), other: &(&str, Vec<Op>)| {
        let mut both = log.clone();
        both.all(one.0, one.1.clone());
        both.all(other.0, other.1.clone());
        both.state()
    };
    (merged(&first, &second), merged(&second, &first))
}

#[test]
fn two_computers_putting_one_destination_make_one_reference_and_both_notes_go_with_it() {
    let mut log = Log::new();
    let task = log.task(ME);
    let before = log.state();
    let (id, mine) = placed(put(&before, task, to(WEB), &device(ME)));
    let (other, theirs) = placed(put(&before, task, to(WEB), &device(OTHER)));
    assert_eq!(id, other);
    log.all(ME, mine);
    log.all(OTHER, theirs);

    let state = log.state();
    assert_eq!(state.tasks[&task].referred.len(), 1);
    assert_eq!(state.tasks[&task].referred[0].notes.len(), 2);
    assert_eq!(notes_of(&state, task).len(), 2);

    log.remove(ME, task, id);
    let gone = log.state();
    assert!(gone.tasks[&task].referred.is_empty());
    assert!(
        notes_of(&gone, task).iter().all(|one| one.body.is_empty()),
        "{:?}",
        notes_of(&gone, task)
    );
}

#[test]
fn changes_to_different_fields_both_survive_in_either_order() {
    let mut log = Log::new();
    let task = log.task(ME);
    let id = log.put(ME, task, to(WEB));
    let before = log.state();
    let renamed = change(
        &before,
        task,
        id,
        Change {
            title: Some(Some("the spec".into())),
            ..Change::default()
        },
        &device(ME),
    )
    .unwrap();
    let retyped = change(
        &before,
        task,
        id,
        Change {
            kind: Some(RefKind::Design),
            ..Change::default()
        },
        &device(OTHER),
    )
    .unwrap();

    let (one, other) = two_offline(&log, (ME, renamed), (OTHER, retyped));

    for state in [one, other] {
        let held = &state.tasks[&task].referred[0];
        assert_eq!(held.title.as_deref(), Some("the spec"));
        assert_eq!(held.kind(), RefKind::Design);
    }
}

#[test]
fn a_late_change_does_not_bring_back_a_reference_taken_off() {
    let mut log = Log::new();
    let task = log.task(ME);
    let id = log.put(ME, task, to(WEB));
    let before = log.state();
    let renamed = change(
        &before,
        task,
        id,
        Change {
            title: Some(Some("too late".into())),
            ..Change::default()
        },
        &device(OTHER),
    )
    .unwrap();
    log.remove(ME, task, id);
    log.all(OTHER, renamed);

    let state = log.state();

    assert!(state.tasks[&task].referred.is_empty());
    assert!(targets_in(&state, task).is_empty());
}

#[test]
fn the_order_two_computers_wrote_in_changes_nothing_the_task_refers_to() {
    let mut log = Log::new();
    let task = log.task(ME);
    let before = log.state();
    let (_, mine) = placed(put(&before, task, titled(WEB, "spec"), &device(ME)));
    let (_, theirs) = placed(put(
        &before,
        task,
        to("https://example.com/other"),
        &device(OTHER),
    ));

    let (one, other) = two_offline(&log, (ME, mine), (OTHER, theirs));

    let held = |state: &State| {
        let mut all: Vec<_> = state.tasks[&task]
            .referred
            .iter()
            .map(|one| {
                (
                    one.id,
                    one.target.clone(),
                    one.title.clone(),
                    one.notes.clone(),
                )
            })
            .collect();
        all.sort();
        all
    };
    assert_eq!(held(&one), held(&other));
    assert_eq!(held(&one).len(), 2);
}

#[test]
fn the_note_is_written_in_the_same_batch_right_after_its_reference() {
    let mut log = Log::new();
    let task = log.task(ME);
    let step = log.step(task);
    let asked = Asked {
        step: Some(step),
        ..to(WEB)
    };
    let (id, ops) = placed(put(&log.state(), task, asked, &device(ME)));

    let [Op::TaskRef { d: said, .. }, Op::TaskLog { d: note, .. }] = ops.as_slice() else {
        panic!("{ops:?}");
    };
    assert_eq!(said.reference, id);
    assert_eq!(said.notes, [note.entry]);
    assert_eq!(note.step, None);
    log.all(ME, ops);
    let state = log.state();
    assert_eq!(state.tasks[&task].journal().count(), 0);
    assert_eq!(notes_of(&state, task).len(), 1);
}

#[test]
fn only_what_an_older_build_can_link_to_carries_a_note() {
    let mut log = Log::new();
    let task = log.task(ME);
    let other = log.task(ME);
    let doc = Ulid::generate();
    log.say(
        ME,
        Op::DocAdd {
            id: doc,
            d: crate::event::DocAdd {
                step_of: None,
                wrote: None,
                guest: false,
                sown: false,
                made: None,
                by: None,
                said: None,
                file: "dev_me-0001".into(),
                order: "a0".into(),
                folder: None,
                page_of: None,
                task_of: None,
                edited: None,
                born_open: false,
            },
        },
    );
    let state = log.state();
    let count = |asked: Asked| {
        let (_, ops) = placed(put(&state, task, asked, &device(ME)));
        ops.iter()
            .filter(|op| matches!(op, Op::TaskLog { .. }))
            .count()
    };

    for target in [
        WEB.to_string(),
        "tisty:doc/dev_me-0001".to_string(),
        format!("tisty:task/{other}"),
        "attachments/map-1a2b3c4d.png".to_string(),
    ] {
        assert_eq!(count(to(&target)), 1, "{target}");
    }
    let bare = [
        a_session(),
        Asked {
            repo: Some("github.com/owner/repo".into()),
            branch: Some("feat/x".into()),
            ..Asked::default()
        },
        Asked {
            commit: Some("0123456789abcdef0123456789abcdef01234567".into()),
            ..Asked::default()
        },
        Asked {
            title: Some("the whiteboard".into()),
            ..Asked::default()
        },
    ];
    for asked in bare {
        assert_eq!(count(asked.clone()), 0, "{asked:?}");
    }
}

#[test]
fn a_reference_cannot_hide_a_note_somebody_wrote() {
    let mut log = Log::new();
    let task = log.task(ME);
    let note = Ulid::generate();
    log.say(
        ME,
        Op::TaskLog {
            id: task,
            d: LogAdd::new(note, "a decision"),
        },
    );
    log.say(
        OTHER,
        Op::TaskRef {
            id: task,
            d: Refer {
                new: true,
                target: Some(WEB.into()),
                notes: vec![note],
                ..Refer::to(Ulid::generate())
            },
        },
    );

    let state = log.state();

    assert_eq!(state.tasks[&task].journal().count(), 1);
    assert!(state.tasks[&task].referred[0].notes.is_empty());
}

#[test]
fn words_added_to_a_note_make_it_a_note_again() {
    let mut log = Log::new();
    let task = log.task(ME);
    log.put(ME, task, to(WEB));
    let note = notes_of(&log.state(), task)[0].clone();
    log.say(
        ME,
        Op::TaskLogEdit {
            id: task,
            d: LogEdit {
                entry: note.id,
                body: format!("{} and why it matters", note.body),
            },
        },
    );

    let state = log.state();

    assert!(notes_of(&state, task).is_empty());
    assert_eq!(state.tasks[&task].journal().count(), 1);
}

fn read_back(asked: Asked) -> (Option<String>, Vec<String>) {
    let mut log = Log::new();
    let task = log.task(ME);
    log.put(ME, task, asked);
    let state = log.state();
    let linked = notes_of(&state, task)
        .iter()
        .flat_map(|one| tisty_markdown::refs::extract(&one.body))
        .map(|one| one.target)
        .collect();
    (state.tasks[&task].referred[0].target.clone(), linked)
}

#[test]
fn an_odd_title_still_gives_a_note_that_reads_back_its_destination() {
    for title in [
        "[draft] (v2)",
        r"back\slash\",
        "`code`",
        "one ` backtick",
        "shipping 🚀",
        "a](https://evil.example/x)",
        "<b>",
    ] {
        let (target, linked) = read_back(titled(WEB, title));
        assert_eq!(linked, [target.unwrap()], "{title}");
    }
}

#[test]
fn an_odd_address_still_gives_a_note_that_reads_back_its_destination() {
    for address in [
        "https://example.com/a_(b)".to_string(),
        "https://example.com/a)b".to_string(),
        "https://example.com/a(b".to_string(),
        "https://example.com/a%20b%28c".to_string(),
        "https://example.com/a?x=1&y=[2]#z".to_string(),
        format!("https://example.com/{}", "a".repeat(1_900)),
    ] {
        for asked in [to(&address), titled(&address, "it")] {
            let (target, linked) = read_back(asked);
            assert_eq!(target.as_deref(), Some(address.as_str()));
            assert_eq!(linked, std::slice::from_ref(&address), "{address}");
        }
    }
}

#[test]
fn a_reference_begins_neither_its_step_nor_its_part() {
    let mut log = Log::new();
    let task = log.task(ME);
    let step = log.step(task);
    let asked = Asked {
        step: Some(step),
        ..to(WEB)
    };
    log.put(ME, task, asked);
    log.put(ME, task, to("https://example.com/whole"));

    let state = log.state();
    let held = &state.tasks[&task];

    assert_eq!(held.stage_of(held.step(step).unwrap()), StepStage::Todo);
    assert_eq!(crate::mother::part_stage(held), StepStage::Todo);
}

#[test]
fn a_reference_holds_nothing_open_and_counts_as_nothing_to_publish() {
    let mut log = Log::new();
    let task = log.task(ME);
    let step = log.step(task);
    log.say(
        ME,
        Op::StepDone {
            id: task,
            d: StepRef { step },
        },
    );
    assert!(crate::mother::all_ticked(&log.state().tasks[&task]));
    log.put(ME, task, to("https://github.com/owner/repo/pull/3"));
    log.put(ME, task, to("https://github.com/owner/repo/issues/4"));

    let state = log.state();
    let held = &state.tasks[&task];

    assert!(crate::mother::all_ticked(held));
    assert!(
        held.records
            .iter()
            .all(|one| !crate::mother::against_done(one))
    );
    assert_eq!(crate::mother::unpublished(held).count(), 0);
}

#[test]
fn a_closed_task_takes_and_gives_up_references_from_a_person_and_an_agent() {
    for who in [ME, AGENT] {
        let mut log = Log::new();
        let task = log.task(ME);
        log.say(
            ME,
            Op::TaskDone {
                id: task,
                filled: false,
            },
        );

        let id = log.put(who, task, to(WEB));
        let held = log.state();
        assert_eq!(held.tasks[&task].referred.len(), 1, "{who}");
        assert_eq!(notes_of(&held, task).len(), 1, "{who}");

        log.remove(who, task, id);
        assert!(log.state().tasks[&task].referred.is_empty(), "{who}");
    }
}

#[test]
fn a_dropped_or_hidden_task_takes_no_reference_even_replayed_from_an_agent() {
    for hidden in [false, true] {
        let mut log = Log::new();
        let task = log.task(ME);
        let id = log.put(ME, task, to(WEB));
        if hidden {
            log.say(
                ME,
                Op::TaskDone {
                    id: task,
                    filled: false,
                },
            );
            log.say(ME, Op::TaskHide { id: task });
        } else {
            log.say(ME, Op::TaskDrop { id: task });
        }
        let state = log.state();
        assert!(state.tasks[&task].put_away());

        assert_eq!(
            put(&state, task, to("https://example.com/more"), &device(AGENT)),
            Err(Refused::PutAway)
        );
        assert_eq!(
            remove(&state, task, id, &device(AGENT)),
            Err(Refused::PutAway)
        );
        log.say(
            AGENT,
            Op::TaskRef {
                id: task,
                d: Refer {
                    new: true,
                    target: Some("https://example.com/raw".into()),
                    ..Refer::to(Ulid::generate())
                },
            },
        );
        log.say(
            AGENT,
            Op::TaskRef {
                id: task,
                d: Refer::off(id),
            },
        );

        let after = log.state();
        let ids: Vec<_> = after.tasks[&task]
            .referred
            .iter()
            .map(|one| one.id)
            .collect();
        assert_eq!(ids, [id], "hidden: {hidden}");
    }
}

#[test]
fn a_pull_request_already_recorded_is_not_referred_and_is_listed_once() {
    let url = "https://github.com/owner/repo/pull/3";
    let mut log = Log::new();
    let task = log.task(ME);
    let record = Ulid::generate();
    let mut d = RecordAdd::new(
        record,
        crate::model::RecordKind::Pr,
        "Fix",
        RecordStage::Open,
    );
    d.url = Some(url.into());
    log.say(ME, Op::TaskRecord { id: task, d });
    let state = log.state();

    assert_eq!(
        put(&state, task, to(url), &device(ME)),
        Ok(Placed::Recorded(record))
    );
    let all = gathered(&state, None, &state.tasks[&task]);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].from, Origin::Record);
}

#[test]
fn asked_on_a_second_step_it_belongs_to_the_task_and_on_the_task_it_stays() {
    let mut log = Log::new();
    let task = log.task(ME);
    let first = log.step(task);
    let second = log.step(task);
    let on = |step| Asked {
        step: Some(step),
        ..to(WEB)
    };
    let id = log.put(ME, task, on(first));
    assert_eq!(log.state().tasks[&task].referred[0].step, Some(first));

    log.put(ME, task, on(second));
    assert_eq!(log.state().tasks[&task].referred[0].step, None);

    let state = log.state();
    assert_eq!(state.tasks[&task].referred.len(), 1);
    assert_eq!(state.tasks[&task].referred[0].id, id);
}

#[test]
fn one_on_the_task_stays_there_until_it_is_moved() {
    let mut log = Log::new();
    let task = log.task(ME);
    let step = log.step(task);
    log.put(ME, task, to(WEB));

    let asked = Asked {
        step: Some(step),
        ..to(WEB)
    };
    log.put(ME, task, asked);

    assert_eq!(log.state().tasks[&task].referred[0].step, None);
}

#[test]
fn the_reference_of_a_step_taken_out_is_read_on_the_task() {
    let mut log = Log::new();
    let task = log.task(ME);
    let step = log.step(task);
    let asked = Asked {
        step: Some(step),
        ..to(WEB)
    };
    log.put(ME, task, asked);
    log.say(
        ME,
        Op::StepRemove {
            id: task,
            d: StepRef { step },
        },
    );

    let state = log.state();
    let all = gathered(&state, None, &state.tasks[&task]);

    assert_eq!(all.len(), 1);
    assert_eq!(all[0].step, None);
}

#[test]
fn a_task_does_not_refer_to_itself() {
    let mut log = Log::new();
    let task = log.task(ME);
    assert_eq!(
        put(
            &log.state(),
            task,
            to(&format!("tisty:task/{task}")),
            &device(ME)
        ),
        Err(Refused::Itself)
    );
}

const FOLDERS: [&str; 3] = [
    r"C:\Users\someone\code\repo",
    "/home/someone/code/repo",
    "file:///C:/Users/someone/code/repo",
];

type Field = (&'static str, fn(String) -> Asked);

#[test]
fn no_folder_is_put_as_a_target_repo_branch_commit_or_agent() {
    let mut log = Log::new();
    let task = log.task(ME);
    let state = log.state();
    let fields: [Field; 5] = [
        ("target", |said| Asked {
            target: Some(said),
            ..Asked::default()
        }),
        ("repo", |said| Asked {
            repo: Some(said),
            title: Some("t".into()),
            ..Asked::default()
        }),
        ("branch", |said| Asked {
            branch: Some(said),
            ..Asked::default()
        }),
        ("commit", |said| Asked {
            commit: Some(said),
            ..Asked::default()
        }),
        ("agent", |said| Asked {
            agent: Some(said),
            title: Some("t".into()),
            ..Asked::default()
        }),
    ];

    for (field, asked) in fields {
        for folder in FOLDERS {
            let said = put(&state, task, asked(folder.into()), &device(ME));
            assert!(said.is_err(), "{field} {folder}: {said:?}");
        }
    }
}

#[test]
fn no_folder_is_put_as_a_computer() {
    let mut log = Log::new();
    let task = log.task(ME);
    let state = log.state();

    for folder in FOLDERS {
        let asked = Asked {
            computer: Some(device(folder)),
            title: Some("t".into()),
            ..Asked::default()
        };
        let said = put(&state, task, asked, &device(ME));
        assert!(said.is_err(), "{folder}: {said:?}");
    }
}

#[test]
fn a_folder_that_arrives_in_a_raw_event_is_lost() {
    let mut log = Log::new();
    let task = log.task(ME);
    for folder in FOLDERS {
        let said = || Some(Some(folder.to_string()));
        log.say(
            AGENT,
            Op::TaskRef {
                id: task,
                d: Refer {
                    new: true,
                    target: Some(folder.into()),
                    repo: said(),
                    branch: said(),
                    commit: said(),
                    agent: said(),
                    computer: Some(Some(device(folder))),
                    ..Refer::to(Ulid::generate())
                },
            },
        );
    }

    let state = log.state();

    assert_eq!(state.tasks[&task].referred.len(), 3);
    for one in &state.tasks[&task].referred {
        assert_eq!(
            (&one.target, &one.repo, &one.branch, &one.commit, &one.agent),
            (&None, &None, &None, &None, &None)
        );
        assert_eq!(one.computer, None);
    }
}

#[test]
fn whoever_writes_it_an_address_keeps_no_user_password_or_token() {
    let address = "https://bob:hunter2pass@example.com/p?page=2&token=ghp_abcdefghijklmnopqrstuvwxyz0123456789";
    let mut log = Log::new();
    let task = log.task(ME);
    log.say(
        AGENT,
        Op::TaskRef {
            id: task,
            d: Refer {
                new: true,
                target: Some(address.into()),
                ..Refer::to(Ulid::generate())
            },
        },
    );

    let raw = log.state();
    let asked = placed(put(&log.state(), task, to(address), &device(ME))).1;

    let kept = raw.tasks[&task].referred[0].target.clone().unwrap();
    for said in [kept, format!("{asked:?}")] {
        for secret in ["bob", "hunter2pass", "ghp_"] {
            assert!(!said.contains(secret), "{secret} in {said}");
        }
    }
}

#[test]
fn carried_from_a_part_to_its_whole_it_keeps_its_id() {
    let mut log = Log::new();
    let whole = log.task(ME);
    let part = log.task(ME);
    let id = log.put(ME, part, titled(WEB, "spec"));

    let ops = carry(&log.state(), part, id, whole, None, &device(ME)).unwrap();
    log.all(ME, ops);
    let state = log.state();

    assert!(state.tasks[&part].referred.is_empty());
    assert!(targets_in(&state, part).is_empty());
    assert_eq!(state.tasks[&whole].referred.len(), 1);
    assert_eq!(state.tasks[&whole].referred[0].id, id);
    assert_eq!(notes_of(&state, whole).len(), 1);
    assert_eq!(state.tasks[&whole].journal().count(), 0);
}

#[test]
fn carried_to_a_task_that_already_has_it_it_only_leaves_the_first() {
    let mut log = Log::new();
    let whole = log.task(ME);
    let part = log.task(ME);
    let id = log.put(ME, part, to(WEB));
    log.put(ME, whole, titled(WEB, "theirs"));
    let was = log.state().tasks[&whole].referred.clone();

    let ops = carry(&log.state(), part, id, whole, None, &device(ME)).unwrap();
    assert!(
        ops.iter()
            .all(|op| !matches!(op, Op::TaskRef { id, .. } if *id == whole))
    );
    log.all(ME, ops);
    let state = log.state();

    assert!(state.tasks[&part].referred.is_empty());
    assert_eq!(state.tasks[&whole].referred, was);
}

#[test]
fn another_target_is_another_reference_that_keeps_the_first_hand_and_hour() {
    let mut log = Log::new();
    let task = log.task(ME);
    let id = log.put(ME, task, titled(WEB, "spec"));
    let first = log.state().tasks[&task].referred[0].clone();
    let aimed = Change {
        target: Some("https://example.com/new".into()),
        ..Change::default()
    };

    let ops = change(&log.state(), task, id, aimed, &device(OTHER)).unwrap();
    log.all(OTHER, ops);
    let state = log.state();

    assert_eq!(state.tasks[&task].referred.len(), 1);
    let now = &state.tasks[&task].referred[0];
    assert_ne!(now.id, id);
    assert_eq!((now.at, &now.by), (first.at, &first.by));
    assert_eq!(targets_in(&state, task), ["https://example.com/new"]);
}

type Kept = (Vec<Vec<Reference>>, Vec<(LogId, String, bool)>);

fn kept(state: &State, tasks: &[TaskId]) -> Kept {
    let referred = tasks
        .iter()
        .map(|id| {
            let mut held = state.tasks[id].referred.clone();
            // A note taken back is empty: which reference still names it changes nothing.
            let says = |note: &LogId| {
                state.tasks[id]
                    .entry(*note)
                    .is_some_and(|one| !one.body.is_empty())
            };
            for one in &mut held {
                one.again = None;
                one.notes.retain(says);
            }
            held
        })
        .collect();
    let written = tasks
        .iter()
        .flat_map(|id| &state.tasks[id].log)
        .filter(|one| !one.body.is_empty())
        .map(|one| (one.id, one.body.clone(), one.backing))
        .collect();
    (referred, written)
}

fn taken_back_and_done_again(log: &Log, tasks: &[TaskId], ops: Vec<Op>) {
    let before = log.state();
    let mut done = log.clone();
    done.all(ME, ops.clone());
    let after = done.state();
    assert_ne!(kept(&before, tasks), kept(&after, tasks));

    let undo = inverse_all(&before, &ops).expect("no inverse");
    let mut undone = done.clone();
    undone.all(ME, undo.clone());
    assert_eq!(kept(&undone.state(), tasks), kept(&before, tasks), "undone");

    let redo = inverse_all(&after, &undo).expect("no redo");
    undone.all(ME, redo);
    assert_eq!(kept(&undone.state(), tasks), kept(&after, tasks), "redone");
}

#[test]
fn putting_a_reference_is_undone_and_redone_whole() {
    let mut log = Log::new();
    let task = log.task(ME);
    let (_, ops) = placed(put(&log.state(), task, titled(WEB, "spec"), &device(ME)));

    taken_back_and_done_again(&log, &[task], ops);
}

#[test]
fn changing_a_reference_is_undone_and_redone_whole() {
    let mut log = Log::new();
    let task = log.task(ME);
    let step = log.step(task);
    let id = log.put(ME, task, titled(WEB, "spec"));
    let changed = Change {
        title: Some(Some("the new spec".into())),
        kind: Some(RefKind::Design),
        step: Some(Some(step)),
        branch: Some(Some("feat/x".into())),
        ..Change::default()
    };
    let ops = change(&log.state(), task, id, changed, &device(ME)).unwrap();

    taken_back_and_done_again(&log, &[task], ops);
}

#[test]
fn changing_the_target_is_undone_and_redone_whole() {
    let mut log = Log::new();
    let task = log.task(ME);
    let id = log.put(ME, task, titled(WEB, "spec"));
    let aimed = Change {
        target: Some("https://example.com/new".into()),
        ..Change::default()
    };
    let ops = change(&log.state(), task, id, aimed, &device(ME)).unwrap();

    taken_back_and_done_again(&log, &[task], ops);
}

#[test]
fn taking_a_reference_off_is_undone_and_redone_whole() {
    let mut log = Log::new();
    let task = log.task(ME);
    let id = log.put(ME, task, titled(WEB, "spec"));
    let ops = remove(&log.state(), task, id, &device(ME)).unwrap();

    taken_back_and_done_again(&log, &[task], ops);
}

#[test]
fn carrying_a_reference_is_undone_and_redone_whole() {
    let mut log = Log::new();
    let whole = log.task(ME);
    let part = log.task(ME);
    let id = log.put(ME, part, titled(WEB, "spec"));
    let ops = carry(&log.state(), part, id, whole, None, &device(ME)).unwrap();

    taken_back_and_done_again(&log, &[part, whole], ops);
}

#[test]
fn taking_back_the_removal_of_one_two_computers_put_keeps_both_notes() {
    let mut log = Log::new();
    let task = log.task(ME);
    let before = log.state();
    let (id, mine) = placed(put(&before, task, to(WEB), &device(ME)));
    let (_, theirs) = placed(put(&before, task, to(WEB), &device(OTHER)));
    log.all(ME, mine);
    log.all(OTHER, theirs);
    let ops = remove(&log.state(), task, id, &device(ME)).unwrap();

    taken_back_and_done_again(&log, &[task], ops);
}

fn notes_after_a_person_takes_one_off(closed: bool) -> Vec<String> {
    let mut log = Log::new();
    let task = log.task(ME);
    let id = log.put(ME, task, to(WEB));
    if closed {
        log.say(
            ME,
            Op::TaskDone {
                id: task,
                filled: false,
            },
        );
    }

    log.remove(ME, task, id);

    notes_of(&log.state(), task)
        .into_iter()
        .map(|one| one.body)
        .collect()
}

#[test]
fn a_person_who_takes_a_reference_off_an_open_task_empties_its_note() {
    assert_eq!(notes_after_a_person_takes_one_off(false), [""]);
}

#[test]
fn a_person_who_takes_a_reference_off_a_closed_task_empties_its_note() {
    assert_eq!(notes_after_a_person_takes_one_off(true), [""]);
}

#[test]
fn an_agent_taking_one_off_an_open_task_leaves_its_note_without_the_link() {
    let mut log = Log::new();
    let task = log.task(ME);
    let id = log.put(ME, task, to(WEB));

    log.remove(AGENT, task, id);
    let state = log.state();

    let bodies: Vec<_> = notes_of(&state, task)
        .into_iter()
        .map(|one| one.body)
        .collect();
    assert_eq!(bodies.len(), 1);
    assert!(
        tisty_markdown::refs::extract(&bodies[0]).is_empty(),
        "{bodies:?}"
    );
}

#[test]
fn an_agent_taking_one_off_a_closed_task_takes_it_off_though_the_note_stays() {
    let mut log = Log::new();
    let task = log.task(ME);
    let id = log.put(ME, task, to(WEB));
    log.say(
        ME,
        Op::TaskDone {
            id: task,
            filled: false,
        },
    );
    let note = notes_of(&log.state(), task)[0].body.clone();

    log.remove(AGENT, task, id);
    let state = log.state();
    let held = &state.tasks[&task];

    assert_eq!(notes_of(&state, task)[0].body, note);
    assert!(held.referred.is_empty());
    assert!(held.references().is_empty());
    assert!(targets_in(&state, task).is_empty());
}

#[test]
fn an_agent_that_carries_what_the_person_put_does_not_sign_it() {
    let mut log = Log::new();
    let part = log.task(ME);
    let whole = log.task(ME);
    let id = log.put(ME, part, to(WEB));
    let ops = carry(&log.state(), part, id, whole, None, &device(AGENT)).unwrap();

    log.clock += 1;
    for op in ops {
        let mut said = event(AGENT, log.clock, op);
        said.seq = log.events.len() as u64;
        said.via = Some("codex".into());
        log.events.push(said);
    }

    let held = log.state().tasks[&whole].referred[0].clone();
    assert_eq!((held.by, held.via), (device(ME), None));
}

#[test]
fn a_reference_s_note_does_not_age_the_state_of_a_task() {
    let mut log = Log::new();
    let task = log.task(ME);
    let before = crate::task_state::last_moved(&log.state().tasks[&task]);

    log.put(ME, task, to(WEB));

    let after = crate::task_state::last_moved(&log.state().tasks[&task]);
    assert_eq!(before, after);
}

fn on_branch(name: &str) -> Asked {
    Asked {
        repo: Some("github.com/acme/app".into()),
        branch: Some(name.into()),
        ..Asked::default()
    }
}

fn called(name: &str) -> Asked {
    Asked {
        title: Some(name.into()),
        ..Asked::default()
    }
}

fn renamed(name: &str) -> Change {
    Change {
        title: Some(Some(name.into())),
        ..Change::default()
    }
}

fn two_at_one_place(step: Option<StepId>, mut log: Log, task: TaskId) -> (Log, RefId) {
    let on_it = |name: &str| Asked {
        step,
        ..called(name)
    };
    let id = log.put(ME, task, on_it("a call"));
    let before = log.state();
    let mine = change(&before, task, id, renamed("the call"), &device(ME)).unwrap();
    let (_, theirs) = placed(put(&before, task, on_it("the call"), &device(OTHER)));
    log.all(ME, mine);
    log.all(OTHER, theirs);
    let state = log.state();
    assert_eq!(state.tasks[&task].referred.len(), 2);
    assert_eq!(gathered(&state, None, &state.tasks[&task]).len(), 1);
    (log, id)
}

#[test]
fn taking_one_off_takes_off_the_other_that_leads_to_the_same_place() {
    let mut log = Log::new();
    let task = log.task(ME);
    let (log, id) = two_at_one_place(None, log, task);
    let ops = remove(&log.state(), task, id, &device(ME)).unwrap();

    let mut off = log.clone();
    off.all(ME, ops.clone());
    assert!(off.state().tasks[&task].referred.is_empty());
    taken_back_and_done_again(&log, &[task], ops);
}

#[test]
fn renaming_or_moving_one_leaves_none_where_it_was() {
    let mut log = Log::new();
    let task = log.task(ME);
    let (one, two) = (log.step(task), log.step(task));
    let (log, id) = two_at_one_place(Some(one), log, task);
    let moved = Change {
        step: Some(Some(two)),
        ..Change::default()
    };
    for (said, left) in [
        (renamed("another"), (Some(one), "another")),
        (moved, (Some(two), "the call")),
    ] {
        let ops = change(&log.state(), task, id, said, &device(ME)).unwrap();
        let mut after = log.clone();
        after.all(ME, ops.clone());
        let state = after.state();
        let listed: Vec<_> = gathered(&state, None, &state.tasks[&task])
            .into_iter()
            .map(|held| (held.step, held.title.unwrap()))
            .collect();
        assert_eq!(listed, [(left.0, left.1.to_string())]);
        taken_back_and_done_again(&log, &[task], ops);
    }
}

#[test]
fn a_branch_changed_for_another_does_not_take_the_one_another_computer_puts() {
    let mut log = Log::new();
    let task = log.task(ME);
    let before = log.state();
    let (_, theirs) = placed(put(&before, task, on_branch("feat/a"), &device(OTHER)));
    let id = log.put(ME, task, on_branch("feat/a"));
    let to_b = Change {
        branch: Some(Some("feat/b".into())),
        ..Change::default()
    };
    let mine = change(&log.state(), task, id, to_b, &device(ME)).unwrap();
    let (one, other) = two_offline(&log, (ME, mine), (OTHER, theirs));

    for state in [one, other] {
        let mut branches: Vec<_> = gathered(&state, None, &state.tasks[&task])
            .into_iter()
            .map(|held| held.branch.unwrap())
            .collect();
        branches.sort();
        assert_eq!(branches, ["feat/a", "feat/b"]);
    }
}

#[test]
fn the_same_address_written_another_way_keeps_a_corrected_kind() {
    let mut log = Log::new();
    let task = log.task(ME);
    let id = log.put(
        ME,
        task,
        Asked {
            kind: Some(RefKind::Design),
            ..to(WEB)
        },
    );
    let again = |target: &str| Change {
        target: Some(target.into()),
        title: Some(Some("the spec".into())),
        ..Change::default()
    };

    let ops = change(
        &log.state(),
        task,
        id,
        again(&format!("{WEB}/")),
        &device(ME),
    )
    .unwrap();
    log.all(ME, ops);
    let kept = log.state().tasks[&task].referred[0].clone();
    assert_eq!((kept.id, kept.kind()), (id, RefKind::Design));
    assert_eq!(kept.title.as_deref(), Some("the spec"));

    let pull = "https://github.com/acme/app/pull/12";
    let ops = change(&log.state(), task, id, again(pull), &device(ME)).unwrap();
    log.all(ME, ops);
    assert_eq!(log.state().tasks[&task].referred[0].kind(), RefKind::Pr);
}

#[test]
fn one_on_another_step_or_another_task_stays_when_the_first_goes() {
    let mut log = Log::new();
    let task = log.task(ME);
    let (one, two) = (log.step(task), log.step(task));
    let beside = log.task(ME);
    log.put(ME, beside, titled(WEB, "spec"));
    let id = log.put(
        ME,
        task,
        Asked {
            step: Some(one),
            ..titled("https://example.com/draft", "spec")
        },
    );
    let before = log.state();
    let aimed = Change {
        target: Some(WEB.into()),
        ..Change::default()
    };
    let mine = change(&before, task, id, aimed, &device(ME)).unwrap();
    let theirs = Asked {
        step: Some(two),
        ..titled(WEB, "theirs")
    };
    let (_, theirs) = placed(put(&before, task, theirs, &device(OTHER)));
    log.all(ME, mine);
    log.say(
        OTHER,
        match &theirs[0] {
            Op::TaskRef { d, .. } => Op::TaskRef {
                id: task,
                d: Refer {
                    reference: Ulid::generate(),
                    ..d.clone()
                },
            },
            _ => unreachable!(),
        },
    );
    log.all(OTHER, theirs[1..].to_vec());

    let state = log.state();
    let listed = gathered(&state, None, &state.tasks[&task]);
    let steps: Vec<_> = listed.iter().map(|held| held.step).collect();
    assert_eq!(steps, [Some(one), Some(two)]);

    let ops = remove(&state, task, listed[0].id, &device(ME)).unwrap();
    taken_back_and_done_again(&log, &[task, beside], ops.clone());
    log.all(ME, ops);
    let left = log.state();
    let held = &left.tasks[&task].referred;
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].step, Some(two));
    let still_backed = notes_of(&left, task)
        .into_iter()
        .filter(|note| !note.body.is_empty())
        .map(|note| note.id)
        .collect::<Vec<_>>();
    assert_eq!(still_backed, held[0].notes);
    assert_eq!(left.tasks[&beside].referred.len(), 1);
}

#[test]
fn one_written_after_another_computer_took_it_off_stays() {
    let mut log = Log::new();
    let task = log.task(ME);
    let id = log.put(ME, task, to(WEB));
    log.remove(ME, task, id);

    assert_eq!(log.put(OTHER, task, titled(WEB, "again")), id);

    let state = log.state();
    assert_eq!(state.tasks[&task].referred.len(), 1);
    assert_eq!(state.tasks[&task].referred[0].by, device(OTHER));
}

#[test]
fn two_files_kept_as_one_stay_on_the_two_steps_they_were_on() {
    let mut log = Log::new();
    let task = log.task(ME);
    let (one, two) = (log.step(task), log.step(task));
    for (step, file) in [
        (one, "attachments/map-1a2b3c4d.png"),
        (two, "attachments/plan-2b3c4d5e.png"),
    ] {
        log.put(
            ME,
            task,
            Asked {
                step: Some(step),
                ..to(file)
            },
        );
    }
    let state = log.state();
    let ops = repointed(
        &state,
        &state.tasks[&task],
        |_| Some("attachments/both-3c4d5e6f.png".into()),
        &device(ME),
    );
    log.all(ME, ops);

    let state = log.state();
    let listed: Vec<_> = gathered(&state, None, &state.tasks[&task])
        .into_iter()
        .map(|held| (held.step, held.target.unwrap()))
        .collect();
    let file = "attachments/both-3c4d5e6f.png".to_string();
    assert_eq!(listed, [(Some(one), file.clone()), (Some(two), file)]);
}

#[test]
fn one_put_unseen_while_another_computer_took_it_off_stays_in_either_order() {
    for asked in [titled(WEB, "theirs"), on_branch("feat/a")] {
        let mut log = Log::new();
        let task = log.task(ME);
        let before = log.state();
        let (id, theirs) = placed(put(&before, task, asked.clone(), &device(OTHER)));
        let mut mine = log.clone();
        mine.put(ME, task, asked.clone());
        let taken = remove(&mine.state(), task, id, &device(ME)).unwrap();

        let mut last = mine.clone();
        last.all(ME, taken.clone());
        last.all(OTHER, theirs.clone());
        let mut between = mine.clone();
        between.all(OTHER, theirs.clone());
        between.all(ME, taken.clone());
        for merged in [last, between] {
            let state = merged.state();
            let listed = gathered(&state, None, &state.tasks[&task]);
            assert_eq!(listed.len(), 1);
            assert_eq!(
                listed[0].title,
                asked.title.clone().or(Some("feat/a".into()))
            );
            let ops = remove(&state, task, id, &device(ME)).unwrap();
            let mut after = merged.clone();
            after.all(ME, ops);
            assert!(after.state().tasks[&task].referred.is_empty());
        }
    }
}

#[test]
fn an_edit_made_apart_does_not_follow_a_reference_to_its_new_branch() {
    let mut log = Log::new();
    let task = log.task(ME);
    let step = log.step(task);
    let id = log.put(ME, task, on_branch("feat/a"));
    let before = log.state();
    let to_b = Change {
        branch: Some(Some("feat/b".into())),
        ..Change::default()
    };
    let edited = Change {
        title: Some(Some("the login".into())),
        step: Some(Some(step)),
        ..Change::default()
    };
    let mine = change(&before, task, id, to_b, &device(ME)).unwrap();
    let theirs = change(&before, task, id, edited, &device(OTHER)).unwrap();
    let (one, other) = two_offline(&log, (ME, mine), (OTHER, theirs));

    assert_eq!(one.tasks[&task].referred, other.tasks[&task].referred);
    let held = &one.tasks[&task].referred;
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].branch.as_deref(), Some("feat/b"));
    assert_eq!((&held[0].title, held[0].step), (&None, None));
}

#[test]
fn one_an_agent_moves_to_a_task_already_dropped_apart_leaves_only_its_link() {
    for (asked, link) in [
        (to(WEB), true),
        (on_branch("feat/a"), false),
        (a_session(), false),
    ] {
        for who in [ME, AGENT] {
            let mut log = Log::new();
            let (from, into) = (log.task(ME), log.task(ME));
            let id = log.put(ME, from, asked.clone());
            let carried = carry(&log.state(), from, id, into, None, &device(who)).unwrap();
            let dropped = vec![Op::TaskDrop { id: into }];
            let (drop_first, move_first) = two_offline(&log, (OTHER, dropped), (who, carried));

            for (state, refused) in [(drop_first, who == AGENT), (move_first, false)] {
                let there = &state.tasks[&into];
                assert!(state.tasks[&from].referred.is_empty());
                assert_eq!(there.referred.is_empty(), refused, "{who}");
                let listed = gathered(&state, None, there);
                assert_eq!(listed.len(), usize::from(link || !refused), "{who}");
            }
        }
    }
}

#[test]
fn one_asked_for_again_outlives_a_removal_that_had_not_seen_it() {
    for asked in [titled(WEB, "spec"), on_branch("feat/a"), a_session()] {
        let mut log = Log::new();
        let task = log.task(ME);
        let (one, two) = (log.step(task), log.step(task));
        let on = |step: StepId| Asked {
            step: Some(step),
            ..asked.clone()
        };
        let id = log.put(ME, task, on(one));
        let before = log.state();
        let held = before.tasks[&task].referred[0].clone();
        let taken = remove(&before, task, id, &device(ME)).unwrap();
        let (_, wanted) = placed(put(&before, task, on(two), &device(OTHER)));
        let (removed_first, asked_first) = two_offline(&log, (ME, taken), (OTHER, wanted));

        for state in [removed_first, asked_first] {
            let left = &state.tasks[&task].referred;
            assert_eq!(left.len(), 1);
            assert_eq!((left[0].id, left[0].step), (id, None));
            assert_eq!((left[0].at, &left[0].by), (held.at, &held.by));
            assert_eq!(left[0].title, held.title);
            let said = notes_of(&state, task)
                .into_iter()
                .filter(|note| !note.body.is_empty())
                .count();
            assert_eq!(said, usize::from(held.target.is_some()));
            let gone = remove(&state, task, id, &device(ME)).unwrap();
            let mut now = state.clone();
            for (at, op) in gone.into_iter().enumerate() {
                now.apply(&event(ME, 1_000 + at as i64, op));
            }
            assert!(now.tasks[&task].referred.is_empty());
        }
    }
}

#[test]
fn asking_again_keeps_what_another_computer_changed_meanwhile() {
    let mut log = Log::new();
    let task = log.task(ME);
    let (one, two) = (log.step(task), log.step(task));
    let on = |step: StepId| Asked {
        step: Some(step),
        ..titled(WEB, "spec")
    };
    let id = log.put(ME, task, on(one));
    let before = log.state();
    let renamed = change(&before, task, id, renamed("the new spec"), &device(ME)).unwrap();
    let mut elsewhere = on(two);
    elsewhere.title = None;
    let (_, wanted) = placed(put(&before, task, elsewhere, &device(OTHER)));
    let (first, second) = two_offline(&log, (ME, renamed), (OTHER, wanted));

    for state in [first, second] {
        let held = &state.tasks[&task].referred;
        assert_eq!(held.len(), 1);
        assert_eq!(held[0].title.as_deref(), Some("the new spec"));
        assert_eq!(held[0].step, None);
    }
}

#[test]
fn asking_again_for_what_is_already_said_writes_nothing() {
    let mut log = Log::new();
    let task = log.task(ME);
    let step = log.step(task);
    let asked = Asked {
        step: Some(step),
        ..titled(WEB, "spec")
    };
    log.put(ME, task, asked.clone());

    let (_, ops) = placed(put(&log.state(), task, asked, &device(OTHER)));

    assert!(ops.is_empty(), "{ops:?}");
}

#[test]
fn asking_again_is_undone_and_redone_whole() {
    for (first, again) in [
        (to(WEB), titled(WEB, "spec")),
        (titled(WEB, "spec"), titled(WEB, "the new spec")),
        (
            a_session(),
            Asked {
                branch: Some("feat/a".into()),
                ..a_session()
            },
        ),
    ] {
        let mut log = Log::new();
        let task = log.task(ME);
        log.put(ME, task, first);
        let (_, ops) = placed(put(&log.state(), task, again, &device(ME)));

        taken_back_and_done_again(&log, &[task], ops);
    }
}

#[test]
fn asking_again_spares_one_taken_off_and_put_anew_meanwhile() {
    let mut log = Log::new();
    let task = log.task(ME);
    let (one, two) = (log.step(task), log.step(task));
    let on = |step: StepId| Asked {
        step: Some(step),
        ..to(WEB)
    };
    let id = log.put(ME, task, on(one));
    let before = log.state();
    let mut mine = log.clone();
    mine.remove(ME, task, id);
    mine.put(ME, task, titled(WEB, "new"));
    let anew: Vec<Op> = mine.events[log.events.len()..]
        .iter()
        .map(|event| event.op.clone())
        .collect();
    let wanted = Asked {
        repo: Some("github.com/acme/app".into()),
        ..on(two)
    };
    let (_, wanted) = placed(put(&before, task, wanted, &device(OTHER)));
    let (first, second) = two_offline(&log, (ME, anew), (OTHER, wanted));

    for state in [first, second] {
        let held = &state.tasks[&task].referred;
        assert_eq!(held.len(), 1);
        assert_eq!(held[0].title.as_deref(), Some("new"));
        assert_eq!(held[0].repo.as_deref(), Some("github.com/acme/app"));
        assert_eq!(held[0].step, None);
    }
}
