use super::*;
use crate::answers::agents_sync::tests::{HERE, Room, room};
use crate::answers::agents_sync::{kept_side, round_now};

const AT: &str = ".codex/AGENTS.md";

fn changed_outside(over: bool) -> Room {
    let mut room = room();
    room.bring(&[AT]);
    let data = room.session.paths.data().to_path_buf();
    let mut ledger = Ledger::open(&data, HERE);
    round_now(&room.session, &room.homes, &mut ledger);
    if over {
        ledger.go_over();
        ledger.keep(&data).unwrap();
    }
    std::fs::write(room.at(AT), "Theirs.\n").unwrap();
    room
}

fn keeps_tisty(room: &mut Room) -> Result<(), String> {
    let at = room.at(AT);
    let told = kept_side(&mut room.session, &room.homes, HERE, &at, true);
    told.map(drop).map_err(|why| why.code.to_string())
}

#[test]
fn before_going_over_the_document_is_written_at_once() {
    let mut room = changed_outside(false);

    keeps_tisty(&mut room).unwrap();

    assert_eq!(room.read(AT), "Codex rules.\n");
}

#[test]
fn with_no_mirror_to_tell_it_says_so_and_leaves_the_file_as_it_was() {
    let mut room = changed_outside(true);

    assert_eq!(keeps_tisty(&mut room), Err("agentHeld".to_owned()));

    assert_eq!(room.read(AT), "Theirs.\n");
    let gone = made_again(&room.session, &[Path::new(&room.at(AT))]).unwrap();
    assert!(gone.is_empty());
}

#[test]
fn the_file_chosen_after_going_over_goes_into_the_document() {
    let mut room = changed_outside(true);
    let at = room.at(AT);

    kept_side(&mut room.session, &room.homes, HERE, &at, false).unwrap();

    let docs = room.session.paths.docs();
    let says = |file: &str| tisty_core::docs::read(&docs, file).unwrap();
    let mut all = room.session.state.docs.values();
    assert!(all.any(|one| says(&one.file).ends_with("Theirs.\n")));
    assert_eq!(room.read(AT), "Theirs.\n");
}

#[test]
fn a_file_is_known_by_where_it_is_though_its_folder_was_taken_away_too() {
    let home = tempfile::tempdir().unwrap();
    let real = std::fs::canonicalize(home.path()).unwrap();

    let at = as_led(&home.path().join("skills/foo/SKILL.md"));

    assert_eq!(at, real.join("skills/foo/SKILL.md"));
}
