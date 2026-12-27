use serde_json::{Value, json};
use tisty_core::docs::print_of_text;

use super::*;
use crate::answers::agent_proposals::approve;
use crate::answers::agents_sync::tests::{HERE, Room, file_brought_from, proposed, room};
use crate::answers::hooks_foreseen::register;
use crate::answers::hooks_original::tests::{SCRIPT, body, set, written};

fn token(end: &str) -> String {
    ["gh", "p_", "Ab1Cd2Ef3Gh4Ij5Kl6Mn7Op8Qr9St0Uv1W", end].concat()
}

fn ruled() -> (Room, String, String) {
    let mut room = room();
    room.bring(&[".claude/CLAUDE.md"]);
    let file = file_brought_from(&room, "CLAUDE.md");
    let words = agents_homes::read(&room.session, &file).unwrap();
    (room, file, words)
}

fn waiting(session: &Session, homes: &Homes, file: &str, kind: Kind) -> Option<Change> {
    let doc = agent_docs::card_of(session, Some(homes), HERE, file).unwrap();
    change_in(session, file, &doc.unwrap(), kind).unwrap()
}

fn told(change: &Change) -> Value {
    serde_json::to_value(change).unwrap()
}

fn has(change: &Value, side: &str, text: &str) -> bool {
    let lines = change["lines"].as_array().unwrap();
    lines.contains(&json!({ "side": side, "text": text }))
}

#[test]
fn what_an_assistant_proposes_is_read_beside_the_approved_words() {
    let (mut room, file, words) = ruled();
    assert!(waiting(&room.session, &room.homes, &file, Kind::Proposal).is_none());
    let print = proposed(&mut room, &file, &words.replace("first", "always"));

    let change = waiting(&room.session, &room.homes, &file, Kind::Proposal).unwrap();
    assert_eq!(change.print, print);
    assert_eq!(change.over, print_of_text(&words));
    let card = agent_docs::card_of(&room.session, Some(&room.homes), HERE, &file).unwrap();
    assert_eq!(change.via, card.unwrap().proposal.unwrap().via);
    let said = told(&change);
    assert!(has(&said, "tisty", "Tests first."), "{said}");
    assert!(has(&said, "file", "Tests always."), "{said}");
    assert_eq!(said["bare"], Value::Null);
    assert!(waiting(&room.session, &room.homes, &file, Kind::Unagreed).is_none());
    assert!(waiting(&room.session, &room.homes, &file, Kind::Apart).is_none());
}

#[test]
fn the_card_is_left_out_while_it_does_not_change_and_the_front_of_the_file_is_not() {
    let (mut room, file, words) = ruled();
    let end = tisty_core::api::syncing::agents::card_split(words.as_bytes())
        .unwrap()
        .0
        .len();
    let (card, own) = words.split_at(end);
    let with = |said: &str| format!("{card}---\nname: rules\ndescription: {said}\n---\n{own}");
    crate::answers::agents_sync::rewritten(&mut room.session, &file, &with("One.")).unwrap();
    proposed(&mut room, &file, &with("Two."));

    let said = told(&waiting(&room.session, &room.homes, &file, Kind::Proposal).unwrap());
    assert!(!said["lines"].to_string().contains("agent:"), "{said}");
    assert!(has(&said, "same", "name: rules"), "{said}");
    assert!(has(&said, "tisty", "description: One."), "{said}");
    assert!(has(&said, "file", "description: Two."), "{said}");
}

#[test]
fn a_card_that_changes_is_shown_whole() {
    let (mut room, file, words) = ruled();
    let after = words.replacen("---\n", "---\ntags: [mine]\n", 1);
    proposed(&mut room, &file, &after);

    let said = told(&waiting(&room.session, &room.homes, &file, Kind::Proposal).unwrap());
    assert!(has(&said, "file", "tags: [mine]"), "{said}");
    assert!(said["lines"].to_string().contains("agent:"), "{said}");
}

#[test]
fn a_secret_comes_covered_and_apart_and_one_that_changes_still_reads_as_a_change() {
    let (mut room, file, words) = ruled();
    let with = |end: &str| format!("{words}API_TOKEN={}\n", token(end));
    crate::answers::agents_sync::rewritten(&mut room.session, &file, &with("aa")).unwrap();
    proposed(&mut room, &file, &with("bb"));

    let change = waiting(&room.session, &room.homes, &file, Kind::Proposal).unwrap();
    let said = told(&change);
    for end in ["aa", "bb"] {
        assert!(!said["lines"].to_string().contains(&token(end)), "{said}");
        assert!(said["bare"].to_string().contains(&token(end)), "{said}");
    }
    let veil = "API_TOKEN••••••••";
    assert!(
        has(&said, "tisty", veil) && has(&said, "file", veil),
        "{said}"
    );
}

#[test]
fn words_not_approved_yet_are_read_beside_the_last_approved_ones() {
    let (mut room, file, words) = ruled();
    let now = words.replace("first", "last");
    tisty_core::docs::write(&room.session.paths.docs(), &file, &now).unwrap();
    room.session.retell(&file, &now, None);

    let change = waiting(&room.session, &room.homes, &file, Kind::Unagreed).unwrap();
    assert_eq!(change.print, print_of_text(&now));
    let said = told(&change);
    assert!(has(&said, "file", "Tests last."), "{said}");
    match said["approved"].as_str().unwrap() {
        "kept" => assert!(has(&said, "tisty", "Tests first."), "{said}"),
        _ => assert!(!said["lines"].to_string().contains("tisty"), "{said}"),
    }
}

#[test]
fn a_proposed_hook_tells_the_files_it_would_be_registered_in_and_that_yes_registers_it() {
    let mut set = set();
    written(&mut set, &body("guard.sh", &["claude-code"], SCRIPT));
    let bin = set.place.home.join("bin");
    crate::answers::agents_sync::tests::put(&bin.join("claude"), "");
    set.place.bins.push(bin);
    let words = agents_homes::read(&set.room.session, &set.file).unwrap();
    let after = body(
        "guard.sh",
        &["claude-code"],
        &format!("{SCRIPT}echo more\n"),
    );
    proposed(&mut set.room, &set.file, &after);

    let (session, file) = (&set.room.session, set.file.as_str());
    let change = waiting(session, &set.room.homes, file, Kind::Proposal).unwrap();
    assert!(change.registers.is_none());
    let change = change.registering(session, Some(&set.place)).unwrap();
    let said = told(&change);
    assert_eq!(said["unregistered"], Value::Null, "{said}");
    assert_eq!(said["registers"]["script"], Value::Null, "{said}");
    let files = said["registers"]["files"].as_array().unwrap();
    assert!(files.iter().any(|one| one["does"] == "writes"), "{said}");

    let print = change.print.clone();
    approve(
        &mut set.room.session,
        &set.file,
        &print,
        &print_of_text(&words),
    )
    .unwrap();
    register(&set.room.session, &set.file, &print, None, Some(&set.place)).unwrap();
    let settings = std::fs::read_to_string(&set.settings).unwrap();
    assert!(settings.contains("guard"), "{settings}");
}

#[test]
fn a_proposed_hook_whose_words_are_not_approved_says_nothing_of_registering() {
    let mut set = set();
    written(&mut set, &body("guard.sh", &["claude-code"], SCRIPT));
    let script = |more: &str| body("guard.sh", &["claude-code"], &format!("{SCRIPT}{more}\n"));
    proposed(&mut set.room, &set.file, &script("echo more"));
    let now = script("echo mine");
    tisty_core::docs::write(&set.room.session.paths.docs(), &set.file, &now).unwrap();
    set.room.session.retell(&set.file, &now, None);

    let (session, file) = (&set.room.session, set.file.as_str());
    let change = waiting(session, &set.room.homes, file, Kind::Proposal).unwrap();
    let said = told(&change.registering(session, Some(&set.place)).unwrap());
    assert_eq!(said["registers"], Value::Null, "{said}");
    assert_eq!(said["unregistered"], Value::Null, "{said}");
}
