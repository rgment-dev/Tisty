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
