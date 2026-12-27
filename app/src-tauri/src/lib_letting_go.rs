use super::{Session, erasing, reading_as};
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

#[test]
fn erasing_a_task_made_twice_takes_the_copy_though_a_clock_that_runs_ahead_dated_it_later() {
    let desk = desk();
    let mut session = Session::at(desk.paths.clone()).unwrap();
    let now = jiff::Timestamp::now();
    let (kept, copy) = (ulid::Ulid::from_parts(1, 1), ulid::Ulid::from_parts(2, 2));
    for (device, id, hours) in [("dev_desk", kept, 0), ("dev_laptop", copy, 1)] {
        let mut d = tisty_core::event::TaskAdd::new("Review the change", "a0");
        d.source = Some("https://github.com/ana/calendar/pull/7".into());
        let who = tisty_core::DeviceId(device.into());
        let when = now + jiff::SignedDuration::from_hours(hours);
        let mut event = tisty_core::Event::new(who.clone(), when, Op::TaskAdd { id, d });
        event.via = Some(tisty_core::agent::through_plugin("kanban-board"));
        tisty_core::Store::open(desk.paths.store(), who)
            .unwrap()
            .append_event(&event)
            .unwrap();
    }
    session.reload().unwrap();
    session
        .commit(Op::TaskDone {
            id: kept,
            filled: false,
        })
        .unwrap();

    assert_eq!(code(erasing(&mut session, kept)), "ok");

    let whole =
        tisty_core::State::replay(&tisty_core::store::read_all(desk.paths.store()).unwrap());
    for state in [&whole, &session.state] {
        assert!(state.is_erased(kept) && state.is_erased(copy));
        assert!(state.tasks.is_empty());
    }
}
