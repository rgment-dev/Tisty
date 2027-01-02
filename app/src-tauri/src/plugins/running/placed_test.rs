use std::cell::Cell;

use super::*;
use crate::plugins::asking::passing::Passing;

const ID: &str = "home-board";

fn told(private: &Path, stop: Answer<()>) -> (bool, Result<(), String>) {
    let ran = Cell::new(false);
    let forget = |place: &str| Passing::default().let_go(private, (ID, place), None);
    let said = unsaid_and_stopped(forget, "notes", || {
        ran.set(true);
        stop
    });
    (ran.get(), said.map_err(|why| why.code.to_string()))
}

#[test]
fn what_runs_in_a_folder_taken_back_stops_though_its_passwords_cannot_be_forgotten() {
    let room = tempfile::tempdir().unwrap();
    let private = room.path();
    let busy = || Err(Refusal::of("busy"));
    assert_eq!(told(private, Ok(())), (true, Ok(())));
    assert_eq!(told(private, busy()), (true, Err("busy".to_owned())));

    std::fs::create_dir_all(private.join("addon-passing").join(format!("{ID}.json"))).unwrap();
    let unwritable = || Err("unwritable".to_owned());
    assert_eq!(told(private, Ok(())), (true, unwritable()));
    assert_eq!(told(private, busy()), (true, unwritable()));
}
