use std::sync::Mutex;

use tisty_core::{Op, Paths, Store};

use super::*;

fn session() -> (tempfile::TempDir, Mutex<Session>) {
    let room = tempfile::tempdir().unwrap();
    let paths = Paths::new(room.path().join("data"), room.path().join("config"));
    (room, Mutex::new(Session::at(paths).unwrap()))
}

fn added(title: &str) -> (ulid::Ulid, Op) {
    let id = ulid::Ulid::generate();
    let d = tisty_core::event::TaskAdd::new(title, "a0");
    (id, Op::TaskAdd { id, d })
}

#[test]
fn a_photo_keeps_saying_what_it_saw_while_the_session_goes_on() {
    let (_room, session) = session();
    let (first, op) = added("before");
    held(&session).commit(op).unwrap();
    let seen = Aside::of(&held(&session));
    let (second, op) = added("after");

    held(&session).commit(op).unwrap();

    assert!(seen.state().tasks.contains_key(&first));
    assert!(!seen.state().tasks.contains_key(&second));
    assert!(held(&session).state.tasks.contains_key(&second));
    assert_eq!(seen.device(), held(&session).store.device());
}

#[test]
fn catching_up_brings_what_another_hand_wrote() {
    let (_room, session) = session();
    let paths = held(&session).paths.clone();
    let other = DeviceId(tisty_core::config::new_device_id());
    let (id, op) = added("from an assistant");
    Store::open(paths.store(), other)
        .unwrap()
        .append(op)
        .unwrap();

    caught_up(&session).unwrap();

    assert!(held(&session).state.tasks.contains_key(&id));
}

fn closes(id: ulid::Ulid, session: &mut Session, seen: &std::cell::Cell<u32>) -> crate::Answer<()> {
    seen.set(seen.get() + 1);
    if session.state.tasks[&id].is_open() {
        session.commit(Op::TaskDone { id, filled: false })?;
    }
    Ok(())
}

#[test]
fn a_choice_that_seems_made_is_weighed_again_on_what_another_hand_wrote() {
    let (_room, session) = session();
    let paths = held(&session).paths.clone();
    let (id, op) = added("to close");
    held(&session).commit(op).unwrap();
    held(&session)
        .commit(Op::TaskDone { id, filled: false })
        .unwrap();
    Store::open(paths.store(), DeviceId(tisty_core::config::new_device_id()))
        .unwrap()
        .append(Op::TaskReopen { id })
        .unwrap();
    assert!(!held(&session).state.tasks[&id].is_open());

    let seen = std::cell::Cell::new(0);
    let said = chosen(&session, |session| closes(id, session, &seen));

    assert!(said.is_ok());
    assert_eq!(seen.get(), 2);
    let kept = projected(&paths, 0).unwrap().state;
    assert!(!kept.tasks[&id].is_open(), "the choice reached the disk");
}

#[test]
fn a_choice_that_writes_reads_nothing_first_though_the_copy_is_behind() {
    let (_room, session) = session();
    let paths = held(&session).paths.clone();
    let (id, op) = added("to close");
    held(&session).commit(op).unwrap();
    let (theirs, op) = added("from an assistant");
    Store::open(paths.store(), DeviceId(tisty_core::config::new_device_id()))
        .unwrap()
        .append(op)
        .unwrap();

    let seen = std::cell::Cell::new(0);
    let said = chosen(&session, |session| closes(id, session, &seen));

    assert!(said.is_ok());
    assert_eq!(seen.get(), 1);
    assert!(!held(&session).state.tasks.contains_key(&theirs));
}

#[test]
fn a_choice_refused_is_answered_at_once_though_the_copy_is_behind() {
    let (_room, session) = session();
    let paths = held(&session).paths.clone();
    let (_, op) = added("from an assistant");
    Store::open(paths.store(), DeviceId(tisty_core::config::new_device_id()))
        .unwrap()
        .append(op)
        .unwrap();

    let seen = std::cell::Cell::new(0);
    let said: crate::Answer<()> = chosen(&session, |_| {
        seen.set(seen.get() + 1);
        Err(crate::Refusal::of("pageOfPage"))
    });

    assert_eq!(said.unwrap_err().code, "pageOfPage");
    assert_eq!(seen.get(), 1);
}
