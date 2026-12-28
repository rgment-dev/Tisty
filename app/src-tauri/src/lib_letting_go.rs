use super::answers::tasks::with_its_copies;
use super::{Session, erasing, reading_as};
use tisty_core::event::TaskPatch;
use tisty_core::{Op, Paths, Reading, TaskId};

struct Desk {
    paths: Paths,
    _tmp: tempfile::TempDir,
}

fn desk() -> Desk {
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::new(tmp.path().join("data"), tmp.path().join("config"));
    std::fs::create_dir_all(paths.docs()).unwrap();
    Desk { _tmp: tmp, paths }
}

fn closed(session: &mut Session, title: &str) -> TaskId {
    let id = ulid::Ulid::generate();
    session
        .commit(Op::TaskAdd {
            id,
            d: tisty_core::event::TaskAdd::new(title, "a0"),
        })
        .unwrap();
    session.commit(Op::TaskDone { id, filled: false }).unwrap();
    id
}

fn code(said: Result<impl std::fmt::Debug, super::Refusal>) -> String {
    match said {
        Ok(_) => "ok".into(),
        Err(refusal) => refusal.code.to_string(),
    }
}

#[test]
fn erasing_keeps_the_rule_the_core_keeps() {
    let desk = desk();
    let mut session = Session::at(desk.paths.clone()).unwrap();
    let open = ulid::Ulid::generate();
    session
        .commit(Op::TaskAdd {
            id: open,
            d: tisty_core::event::TaskAdd::new("still open", "a0"),
        })
        .unwrap();
    let errand = closed(&mut session, "buy bread");
    let kept = closed(&mut session, "the certificate");
    reading_as(&mut session, kept, Reading::Story).unwrap();

    assert_eq!(code(erasing(&mut session, open)), "onlyArchivedGoes");
    assert_eq!(code(erasing(&mut session, kept)), "storyStays");
    assert_eq!(
        code(erasing(&mut session, ulid::Ulid::generate())),
        "notATaskId"
    );
    assert_eq!(code(erasing(&mut session, errand)), "ok");
    assert!(session.state.is_erased(errand));
}

#[test]
fn converting_is_for_what_is_closed_and_not_a_routine() {
    let desk = desk();
    let mut session = Session::at(desk.paths.clone()).unwrap();
    let open = ulid::Ulid::generate();
    session
        .commit(Op::TaskAdd {
            id: open,
            d: tisty_core::event::TaskAdd::new("still open", "a0"),
        })
        .unwrap();
    let turn = ulid::Ulid::generate();
    let mut d = tisty_core::event::TaskAdd::new("pills", "a1");
    d.after = Some(ulid::Ulid::generate());
    session.commit(Op::TaskAdd { id: turn, d }).unwrap();
    session
        .commit(Op::TaskDone {
            id: turn,
            filled: false,
        })
        .unwrap();
    let errand = closed(&mut session, "buy bread");

    assert_eq!(
        code(reading_as(&mut session, open, Reading::Story)),
        "onlyClosedConverts"
    );
    assert_eq!(
        code(reading_as(&mut session, turn, Reading::Trace)),
        "routineReadsAsRoutine"
    );
    let told = reading_as(&mut session, errand, Reading::Story).unwrap();
    assert_eq!(told.read_as, Some(Reading::Story));
    assert_eq!(code(erasing(&mut session, errand)), "storyStays");
    assert_eq!(code(erasing(&mut session, turn)), "routineStays");
}

/// A closed root with no repeat left reads as a trace by itself; the turn hanging from it
/// makes it a routine's to the state, so the window refuses to erase it.
#[test]
fn a_bare_root_a_turn_hangs_from_is_never_erased() {
    let desk = desk();
    let mut session = Session::at(desk.paths.clone()).unwrap();
    let root = closed(&mut session, "pills");
    let turn = ulid::Ulid::generate();
    let mut d = tisty_core::event::TaskAdd::new("pills", "a1");
    d.after = Some(root);
    session.commit(Op::TaskAdd { id: turn, d }).unwrap();
    session
        .commit(Op::TaskDone {
            id: turn,
            filled: false,
        })
        .unwrap();
    let errand = closed(&mut session, "buy bread");

    assert_eq!(code(erasing(&mut session, root)), "routineStays");
    assert_eq!(code(erasing(&mut session, errand)), "ok");
    assert!(session.state.tasks.contains_key(&root));
}

fn wrote_elsewhere(desk: &Desk, device: &str, when: jiff::Timestamp, op: Op) {
    let who = tisty_core::DeviceId(device.into());
    let mut event = tisty_core::Event::new(who.clone(), when, op);
    event.via = Some(tisty_core::agent::through_plugin("kanban-board"));
    tisty_core::Store::open(desk.paths.store(), who)
        .unwrap()
        .append_event(&event)
        .unwrap();
}

fn made_twice(desk: &Desk, session: &mut Session, now: jiff::Timestamp) -> (TaskId, TaskId) {
    let (kept, copy) = (ulid::Ulid::from_parts(1, 1), ulid::Ulid::from_parts(2, 2));
    for (device, id, hours) in [("dev_desk", kept, 0), ("dev_laptop", copy, 1)] {
        let mut d = tisty_core::event::TaskAdd::new("Review the change", "a0");
        d.source = Some("https://github.com/ana/calendar/pull/7".into());
        let when = now + jiff::SignedDuration::from_hours(hours);
        wrote_elsewhere(desk, device, when, Op::TaskAdd { id, d });
    }
    session.reload().unwrap();
    assert_eq!(session.state.tasks[&copy].twin_of, Some(kept));
    (kept, copy)
}

#[test]
fn a_copy_written_on_a_moment_ago_is_neither_dropped_nor_put_away_with_its_task() {
    type Asked = fn(&tisty_core::State, TaskId) -> Vec<Op>;
    let asked: [Asked; 2] = [
        |state, id| state.dropping(id),
        |state, id| state.putting_away(id, true),
    ];
    for ops in asked {
        let desk = desk();
        let mut session = Session::at(desk.paths.clone()).unwrap();
        let now = jiff::Timestamp::now();
        let (kept, copy) = made_twice(&desk, &mut session, now);
        let d = TaskPatch {
            title: Some("Review it with Ana".into()),
            ..Default::default()
        };
        let when = now + jiff::SignedDuration::from_hours(2);
        wrote_elsewhere(&desk, "dev_laptop", when, Op::TaskUpdate { id: copy, d });

        let task = with_its_copies(&mut session, kept, |state| ops(state, kept)).unwrap();

        assert!(!task.is_open() || task.hidden);
        let left = &session.state.tasks[&copy];
        assert!(left.is_open() && !left.hidden && left.twin_of.is_none());
    }
}

#[test]
fn erasing_a_task_made_twice_takes_the_copy_though_a_clock_that_runs_ahead_dated_it_later() {
    let desk = desk();
    let mut session = Session::at(desk.paths.clone()).unwrap();
    let now = jiff::Timestamp::now();
    let (kept, copy) = made_twice(&desk, &mut session, now);
    let done = session.state.completing(kept, now.in_tz("UTC").unwrap());
    session.commit_all(done).unwrap();

    let mut erased = erasing(&mut session, kept).ok().unwrap();
    erased.sort();
    assert_eq!(erased, [kept, copy]);

    let whole =
        tisty_core::State::replay(&tisty_core::store::read_all(desk.paths.store()).unwrap());
    for state in [&whole, &session.state] {
        assert!(state.is_erased(kept) && state.is_erased(copy));
        assert!(state.tasks.is_empty());
    }
}
