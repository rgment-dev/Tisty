use tisty_core::event::TaskAdd;

use super::*;

fn opened(room: &Path) -> Session {
    let paths = tisty_core::Paths::new(room.join("data"), room.join("config"));
    Session::at(paths).unwrap()
}

fn adding(title: &str) -> (tisty_core::TaskId, Vec<Op>) {
    let id = ulid::Ulid::generate();
    let d = TaskAdd {
        date: Some(tisty_core::DateSpec::all_day(
            jiff::civil::date(2026, 12, 28),
            "America/Santiago",
        )),
        ..TaskAdd::new(title, "a0")
    };
    (id, vec![Op::TaskAdd { id, d }])
}

#[test]
fn a_capture_kept_on_the_way_out_is_filed_at_the_next_start_as_it_was_read() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let private = session.paths.private();
    let (first, ops) = adding("pagar la luz");
    keep(&private, "quick", "pagar la luz", ops);
    let (second, ops) = adding("llamar a Ana");
    keep(&private, "main", "llamar a Ana", ops);
    drop(session);

    session = opened(room.path());
    filed(&mut session);

    let task = &session.state.tasks[&first];
    assert_eq!(task.title, "pagar la luz");
    assert_eq!(
        task.date.as_ref().unwrap().at.date(),
        jiff::civil::date(2026, 12, 28),
        "the day it was read as, not one worked out again",
    );
    assert_eq!(session.state.tasks[&second].title, "llamar a Ana");
    assert!(!at(&private).exists());
}

#[test]
fn one_already_there_is_not_filed_twice() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let (_, ops) = adding("pagar la luz");
    keep(
        &session.paths.private(),
        "quick",
        "pagar la luz",
        ops.clone(),
    );
    session.commit_all(ops).unwrap();
    let written = session.log().unwrap().len();

    filed(&mut session);

    assert_eq!(session.log().unwrap().len(), written);
    assert!(!at(&session.paths.private()).exists());
}

#[test]
fn two_that_open_at_once_file_it_once_and_never_over_what_was_done_since() {
    let room = tempfile::tempdir().unwrap();
    let (mut one, mut other) = (opened(room.path()), opened(room.path()));
    let (id, ops) = adding("pagar la luz");
    let private = one.paths.private();
    keep(&private, "quick", "pagar la luz", ops.clone());
    filed(&mut one);
    one.commit(Op::TaskDone { id, filled: false }).unwrap();
    keep(&private, "quick", "pagar la luz", ops);

    filed(&mut other);

    let added = |one: &Event| matches!(one.op, Op::TaskAdd { .. });
    assert_eq!(
        other.log().unwrap().iter().filter(|one| added(one)).count(),
        1
    );
    assert_eq!(other.state.tasks[&id].status, tisty_core::Status::Done);
}

#[test]
fn a_store_that_is_only_busy_keeps_it_for_the_next_start_without_a_word() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let private = session.paths.private();
    let (id, ops) = adding("pagar la luz");
    keep(&private, "quick", "pagar la luz", ops);
    let lock = session
        .paths
        .store()
        .join(&session.config.device_id.0)
        .join(".lock");
    let held = std::fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(lock)
        .unwrap();
    held.lock().unwrap();

    filed(&mut session);
    assert_eq!(asked(&private), None);
    assert_eq!(read(&private).len(), 1);

    held.unlock().unwrap();
    filed(&mut session);
    assert!(session.state.tasks.contains_key(&id));
}

#[test]
fn one_refused_for_good_is_put_to_the_person_and_goes_once_they_send_it() {
    let room = tempfile::tempdir().unwrap();
    let private = room.path();
    keep(private, "quick", " pagar la luz ", adding("pagar la luz").1);
    assert_eq!(asked(private), None);
    changed(private, |all| all[0].refused = true);

    assert_eq!(asked(private).as_deref(), Some("pagar la luz"));
}

#[test]
fn what_the_person_still_has_in_the_window_they_stayed_in_is_not_filed_for_them() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let private = session.paths.private();
    keep(&private, "main", "en su campo", adding("en su campo").1);
    let (quick, ops) = adding("de la captura rápida");
    keep(&private, "quick", "de la captura rápida", ops);

    back_in(&private, "main");
    filed(&mut session);

    assert_eq!(session.state.tasks.keys().collect::<Vec<_>>(), [&quick]);
}

#[test]
fn a_file_that_cannot_be_read_stops_nothing() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let private = session.paths.private();
    std::fs::create_dir_all(&private).unwrap();
    std::fs::write(at(&private), "not one of ours").unwrap();

    filed(&mut session);
    let (id, ops) = adding("pagar la luz");
    keep(&private, "quick", "pagar la luz", ops);
    filed(&mut session);

    assert!(session.state.tasks.contains_key(&id));
}
