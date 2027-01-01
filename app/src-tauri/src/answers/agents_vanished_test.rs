use super::{Ledger, restored_here};
use crate::answers::agents_sync::round_now;
use crate::answers::agents_sync::tests::{HERE, Room, doc_here, put, room};
use std::path::Path;
use tisty_core::agents::{GLOBAL, Kind};
use tisty_core::mirror::{Book, Finish};

const CLAUDE_SKILL: &str = ".claude/skills/voice/SKILL.md";
const SHARED_SKILL: &str = ".agents/skills/voice/SKILL.md";
const SAID: &str = "Speak plainly.\n";

fn written_everywhere() -> Room {
    let mut room = room();
    room.bring(&[".claude/CLAUDE.md", ".claude/rules/tone.md"]);
    doc_here(&mut room, GLOBAL, Kind::Skill, "voice/SKILL.md", SAID);
    let mut ledger = Ledger::open(room.session.paths.data(), HERE);
    round_now(&room.session, &room.homes, &mut ledger);
    assert_eq!(room.read(CLAUDE_SKILL), SAID);
    assert_eq!(room.read(SHARED_SKILL), SAID);
    assert_eq!(room.look().vanished, 0);
    room
}

#[test]
fn the_look_counts_only_files_taken_away_whole() {
    let room = written_everywhere();
    std::fs::remove_file(room.at(CLAUDE_SKILL)).unwrap();
    assert_eq!(room.look().vanished, 1);

    put(
        std::path::Path::new(&room.at(SHARED_SKILL)),
        "My own voice.\n",
    );
    assert_eq!(
        room.look().vanished,
        1,
        "an edited file is not a vanished one"
    );
}

#[test]
fn restoring_brings_back_the_vanished_file_and_leaves_an_edited_one_alone() {
    let room = written_everywhere();
    std::fs::remove_file(room.at(CLAUDE_SKILL)).unwrap();
    put(
        std::path::Path::new(&room.at(SHARED_SKILL)),
        "My own voice.\n",
    );

    let out = restored_here(&room.session, &room.homes, HERE).unwrap();
    assert_eq!((out.wrote, out.failed), (1, 0));
    assert_eq!(room.read(CLAUDE_SKILL), SAID);
    assert_eq!(room.read(SHARED_SKILL), "My own voice.\n");
    assert_eq!(room.look().vanished, 0);

    let again = restored_here(&room.session, &room.homes, HERE).unwrap();
    assert_eq!((again.wrote, again.failed), (0, 0));
}

fn gone_over() -> Room {
    let room = written_everywhere();
    let data = room.session.paths.data();
    let mut ledger = Ledger::open(data, HERE);
    ledger.go_over();
    ledger.keep(data).unwrap();
    room
}

#[test]
fn a_file_only_a_mirror_ever_wrote_counts_once_somebody_takes_it_away() {
    let mut room = gone_over();
    doc_here(&mut room, GLOBAL, Kind::Skill, "late/SKILL.md", SAID);
    let at = room.at(".claude/skills/late/SKILL.md");
    assert_eq!(room.look().vanished, 0, "nobody wrote it yet");

    let machine = tisty_core::machine::here().unwrap();
    Book::change(&room.session.paths.mirrors(), &machine, |book| {
        book.known(Path::new(&at), "any", "any", "any", Finish::default());
    })
    .unwrap();

    assert_eq!(room.look().vanished, 1);
}

#[test]
fn mirrors_that_cannot_be_read_stop_nothing_else_from_being_written_again() {
    let room = gone_over();
    std::fs::remove_file(room.at(CLAUDE_SKILL)).unwrap();
    std::fs::create_dir_all(room.session.paths.mirrors()).unwrap();
    std::fs::write(room.session.paths.mirrors().join("book.json"), "{").unwrap();

    let out = restored_here(&room.session, &room.homes, HERE).unwrap();

    assert_eq!((out.wrote, out.failed), (0, 1));
}
