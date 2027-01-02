use std::path::Path;

use tisty_core::agents::{GLOBAL, Kind, Ledger};

use super::{Led, followed, taken_out, told};
use crate::answers::agents_sync::tests::shared_rules_tests::{applied, round, rules_room};
use crate::answers::agents_sync::tests::{
    HERE, Room, answered, doc_here, doc_of_file, file_brought_from, put,
};

const MEMORY: &str = ".gemini/GEMINI.md";
const A: &str = ".gemini/shared-a.md";

fn two_rules() -> (Room, String) {
    let mut room = rules_room();
    let a = applied(&mut room, "a.md", "A.\n");
    applied(&mut room, "b.md", "B.\n");
    assert_eq!(
        room.read(MEMORY),
        "- remembered\n@shared-a.md\n@shared-b.md\n"
    );
    (room, a)
}

fn seen(room: &Room) -> Vec<(String, bool)> {
    let all = told(&room.session, &room.homes, HERE);
    assert!(all.iter().all(|one| one.at == room.at(MEMORY)));
    all.into_iter().map(|one| (one.line, one.gone)).collect()
}

fn follow(room: &Room) {
    let mut ledger = Ledger::open(room.session.paths.data(), HERE);
    followed(&room.session, &room.homes, &mut ledger);
}

fn lines(all: &[(&str, bool)]) -> Vec<(String, bool)> {
    let all = all.iter();
    all.map(|(line, gone)| ((*line).to_owned(), *gone))
        .collect()
}

#[test]
fn only_the_lines_tisty_put_that_are_still_there_are_told() {
    let (room, _) = two_rules();
    let memory = room.at(MEMORY);
    put(
        Path::new(&memory),
        "- remembered\n@shared-a.md\n@mine.md\n```\n@shared-b.md\n```\n",
    );
    assert_eq!(seen(&room), lines(&[("@shared-a.md", false)]));

    std::fs::remove_file(room.at(A)).unwrap();
    assert_eq!(seen(&room), lines(&[("@shared-a.md", true)]));

    std::fs::remove_file(&memory).unwrap();
    assert!(seen(&room).is_empty());
    assert!(told(&rules_room().session, &room.homes, HERE).is_empty());
}

#[test]
fn a_line_taken_out_leaves_alone_and_no_round_puts_it_back() {
    let (room, _) = two_rules();
    let left = taken_out(&room.session, &room.homes, HERE, "@shared-a.md").unwrap();
    let words: Vec<&Led> = left.iter().collect();
    assert_eq!(words.len(), 1);
    assert_eq!(words[0].line, "@shared-b.md");

    let now = "- remembered\n@shared-b.md\n";
    assert_eq!(room.read(MEMORY), now);
    assert_eq!(room.read(A), "A.\n");
    let again = round(&room);
    assert_eq!(again.unled, ["gemini"], "it was the person");
    assert_eq!(room.read(MEMORY), now);
}

#[test]
fn a_line_that_is_not_tistys_is_never_taken_out() {
    let (room, _) = two_rules();
    let was = "- remembered\n@shared-a.md\n@mine.md\n";
    put(Path::new(&room.at(MEMORY)), was);
    for line in ["@mine.md", "- remembered", "shared-a.md", ""] {
        taken_out(&room.session, &room.homes, HERE, line).unwrap();
        assert_eq!(room.read(MEMORY), was, "{line}");
    }
}

#[test]
fn a_rule_gone_from_everywhere_takes_its_line_and_another_keeps_its_own() {
    let (mut room, a) = two_rules();
    let was = room.read(MEMORY);
    follow(&room);
    assert_eq!(room.read(MEMORY), was, "both are there");

    std::fs::remove_file(room.at(A)).unwrap();
    follow(&room);
    assert_eq!(room.read(MEMORY), was, "the person deleted one in use");
    round(&room);

    let doc = doc_of_file(&room, &a).to_string();
    room.session.drop_doc(&doc).unwrap();
    follow(&room);
    assert_eq!(
        room.read(MEMORY),
        "- remembered\n@shared-b.md\n",
        "nothing leads to it any more"
    );

    let ledger = Ledger::open(room.session.paths.data(), HERE);
    let memory = room.at(MEMORY);
    assert!(
        !ledger.led(Path::new(&memory), Some("@shared-a.md")),
        "it was Tisty, so its rule may come back with it"
    );
}

#[test]
fn a_rule_that_left_while_its_file_waits_for_an_answer_keeps_its_line() {
    let (mut room, a) = two_rules();
    let doc = doc_of_file(&room, &a).to_string();
    room.session.drop_doc(&doc).unwrap();
    round(&room);
    let was = room.read(MEMORY);
    follow(&room);
    assert_eq!(room.read(MEMORY), was);

    answered(&mut room, A, true);
    assert_eq!(room.read(MEMORY), "- remembered\n@shared-b.md\n");
    doc_here(&mut room, GLOBAL, Kind::Rule, "c.md", "C.\n");
    follow(&room);
    assert_eq!(room.read(MEMORY), "- remembered\n@shared-b.md\n");
}

#[test]
fn the_first_line_of_all_leaves_without_the_marks_of_the_others() {
    let mut room = rules_room();
    doc_here(&mut room, "gemini", Kind::Rule, "tisty-rules.md", "Old.\n");
    round(&room);
    applied(&mut room, "a.md", "A.\n");
    applied(&mut room, "b.md", "B.\n");
    taken_out(&room.session, &room.homes, HERE, "@shared-a.md").unwrap();
    assert_eq!(
        room.read(MEMORY),
        "- remembered\n@tisty-rules.md\n@shared-b.md\n"
    );

    let old = file_brought_from(&room, "tisty-rules.md");
    let doc = doc_of_file(&room, &old).to_string();
    room.session.drop_doc(&doc).unwrap();
    std::fs::remove_file(room.at(".gemini/tisty-rules.md")).unwrap();
    follow(&room);

    let left = "- remembered\n@shared-b.md\n";
    assert_eq!(room.read(MEMORY), left);
    assert_eq!(seen(&room), lines(&[("@shared-b.md", false)]));
    let again = round(&room);
    assert_eq!(again.unled, ["gemini"], "it was the person");
    assert_eq!(room.read(MEMORY), left);
}
