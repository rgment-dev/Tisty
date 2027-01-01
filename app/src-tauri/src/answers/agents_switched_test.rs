use tisty_core::api::syncing::agents;
use tisty_core::api::syncing::mirror::{Pause, named};
use tisty_core::model::Kept;

use super::*;
use crate::answers::agents_sync::tests::{HERE, Room as Lab, room};
use crate::answers::agents_sync::{brought_home, consented_here, turned};

fn went_over() -> Lab {
    let mut room = room();
    room.bring(&[".claude/CLAUDE.md"]);
    let data = room.session.paths.data();
    let mut ledger = Ledger::open(data, HERE);
    ledger.go_over();
    ledger.keep(data).unwrap();
    room
}

fn turn(room: &Lab, assistant: Option<&str>, on: bool) -> Result<(), String> {
    let told = turned(&room.session, &room.homes, HERE, assistant, on);
    told.map(drop).map_err(|why| why.code.to_string())
}

fn syncs(room: &Lab, assistant: &str) -> bool {
    Ledger::open(room.session.paths.data(), HERE).syncs(assistant)
}

fn book(room: &Lab) -> Book {
    let machine = tisty_core::machine::here().unwrap();
    Book::open(&room.session.paths.mirrors(), &machine).unwrap()
}

fn paused(room: &Lab) -> Vec<&'static str> {
    let book = book(room);
    let links = [
        ("claude-rules", "claude"),
        ("codex-main", "codex"),
        ("copilot-main", "copilot"),
        ("all-rules", "copilot"),
    ];
    let stands = |key: &str, place: &str| book.paused(&named(&places::whose(), key), "any", place);
    let all = links.into_iter().filter(|(key, place)| stands(key, place));
    all.map(|(key, _)| key).collect()
}

fn whole(key: &str) -> Pause {
    Pause {
        mirror: named(&places::whose(), key),
        doc: None,
        place: None,
    }
}

fn says(room: &Lab, how: impl FnOnce(&mut Book)) {
    let machine = tisty_core::machine::here().unwrap();
    Book::change(&room.session.paths.mirrors(), &machine, how).unwrap();
}

#[test]
fn turned_off_after_going_over_pauses_the_mirror() {
    let room = went_over();

    turn(&room, Some("copilot"), false).unwrap();

    assert_eq!(paused(&room), ["copilot-main", "all-rules"]);
    assert!(!syncs(&room, "copilot"));
    turn(&room, Some("copilot"), true).unwrap();
    assert_eq!(paused(&room), [""; 0]);
    assert!(syncs(&room, "copilot"));
}

#[test]
fn one_off_by_itself_stays_off_once_all_are_back_on() {
    let room = went_over();
    turn(&room, Some("codex"), false).unwrap();

    turn(&room, None, false).unwrap();

    assert_eq!(paused(&room).len(), 4);
    turn(&room, None, true).unwrap();
    assert_eq!(paused(&room), ["codex-main"]);
}

#[test]
fn what_the_person_paused_apart_is_not_let_go_on_by_a_switch() {
    let room = went_over();
    turn(&room, Some("copilot"), false).unwrap();
    says(&room, |book| book.pause(whole("copilot-main"), true));

    let told = turn(&room, Some("copilot"), true);

    assert_eq!(told, Err("pluginPlaceHeld".to_owned()));
    assert_eq!(paused(&room), ["copilot-main"]);
    assert!(syncs(&room, "copilot"));
}

#[test]
fn nothing_reads_as_off_while_the_mirrors_cannot_be_told() {
    let room = went_over();
    says(&room, |_| ());
    std::fs::write(room.session.paths.mirrors().join("book.json"), "{").unwrap();

    let told = turn(&room, Some("claude"), false);

    assert_eq!(told, Err("unreadable".to_owned()));
    assert!(syncs(&room, "claude"));
}

#[test]
fn before_going_over_a_switch_says_nothing_to_the_mirrors() {
    let mut room = room();
    room.bring(&[".claude/CLAUDE.md"]);

    turn(&room, None, false).unwrap();

    assert!(!room.session.paths.mirrors().exists());
}

#[test]
fn saying_yes_again_to_syncing_lets_go_of_what_the_switch_of_all_stopped() {
    let room = went_over();
    turn(&room, None, false).unwrap();

    consented_here(&room.session, &room.homes, HERE, None).unwrap();
    assert_eq!(paused(&room).len(), 4);

    consented_here(&room.session, &room.homes, HERE, Some(true)).unwrap();
    assert_eq!(paused(&room), [""; 0]);
}

#[test]
fn each_place_goes_by_the_assistant_the_old_round_turns_it_off_with() {
    let room = room();
    for folder in [".cursor", ".kiro", ".gemini/config", ".gemini/antigravity"] {
        std::fs::create_dir_all(room.at(folder)).unwrap();
    }

    let all = places::rooms(&room.homes);

    let all: Vec<_> = all.iter().map(|(place, _, one)| (*place, *one)).collect();
    let told = [
        ("claude", "claude"),
        ("codex", "codex"),
        ("copilot", "copilot"),
        ("gemini", "gemini"),
        ("cursor", "cursor"),
        ("agents", "codex"),
        ("antigravity", "antigravity"),
        ("kiro", "kiro"),
        ("antigravity-skills", "antigravity"),
    ];
    assert_eq!(all, told);
}

#[test]
fn both_skill_folders_of_antigravity_go_by_its_switch() {
    let room = went_over();
    for folder in [".gemini/config", ".gemini/antigravity"] {
        std::fs::create_dir_all(room.at(folder)).unwrap();
    }

    turn(&room, Some("antigravity"), false).unwrap();

    let all_skills = named(&places::whose(), "all-skills");
    for place in ["antigravity-skills", "antigravity-own"] {
        assert!(book(&room).paused(&all_skills, "any", place), "{place}");
    }
}

#[test]
fn a_link_with_no_folder_here_stands_still_while_all_are_off() {
    let room = went_over();

    turn(&room, None, false).unwrap();

    let cursor = named(&places::whose(), "cursor-skills");
    assert!(book(&room).paused(&cursor, "any", "cursor"));
    turn(&room, None, true).unwrap();
    assert!(!book(&room).paused(&cursor, "any", "cursor"));
}

#[test]
fn a_yes_to_syncing_names_what_the_person_paused_by_hand_and_leaves_it_so() {
    let mut room = went_over();
    turn(&room, None, false).unwrap();
    let one = Pause {
        doc: Some("one".into()),
        ..whole("copilot-main")
    };
    says(&room, |book| book.pause(one.clone(), true));
    let (ledger, _, _) = consented_here(&room.session, &room.homes, HERE, Some(true)).unwrap();

    let told = brought_home(&mut room.session, &room.homes, ledger, &[], Vec::new()).unwrap();

    assert_eq!(told.paused, ["copilot"]);
    assert!(book(&room).stands_still(&one));
    assert_eq!(paused(&room), [""; 0]);
}

#[test]
fn a_document_stopped_by_itself_on_going_over_goes_on_with_the_switch_of_its_assistant() {
    let mut room = went_over();
    room.bring(&[".codex/AGENTS.md"]);
    let mut docs = room.session.state.docs.values();
    let held = |one: &&Kept| {
        let says = tisty_core::docs::read(&room.session.paths.docs(), &one.file).unwrap();
        says.contains("codex/rule/AGENTS.md")
    };
    let alone = Pause {
        doc: Some(docs.find(held).unwrap().id.to_string()),
        place: Some("codex".into()),
        ..whole("codex-override")
    };
    let machine = tisty_core::machine::here().unwrap();
    let went = serde_json::json!({
        "machine": machine, "links": [], "paused": [alone], "let_out": [],
    });
    let at = agents::folder(room.session.paths.data()).join("went.json");
    std::fs::write(at, went.to_string()).unwrap();
    says(&room, |book| book.pause_aside(alone.clone(), true));

    turn(&room, Some("claude"), true).unwrap();
    assert!(book(&room).stands_still(&alone), "it is of another");

    turn(&room, Some("codex"), true).unwrap();
    assert!(!book(&room).stands_still(&alone));

    says(&room, |book| book.pause(alone.clone(), true));
    turn(&room, Some("codex"), false).unwrap();
    turn(&room, Some("codex"), true).unwrap();
    assert!(book(&room).stands_still(&alone), "the person holds it back");
}
