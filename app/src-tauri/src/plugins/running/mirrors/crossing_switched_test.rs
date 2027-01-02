use tisty_core::api::syncing::agents::Kind;

use super::tests::{Lab, from_1_61, machine, next};
use super::*;
use crate::answers::agents_switched::{LetGo, left, off_by_switch_in, resumed_in};
use crate::answers::agents_sync::tests::{doc_here, room};
use crate::answers::agents_sync::turned;
use crate::plugins::kept::mirrors::pausing::{Who, pause};

const SKILL: &str = ".agents/skills/x/SKILL.md";

fn turn(lab: &Lab, assistant: Option<&str>, on: bool) {
    let session = held(&lab.session);
    turned(&session, &lab.homes, &machine(), assistant, on).unwrap();
}

/// What the place of the switches says is still paused.
fn still(lab: &Lab) -> Vec<(&'static str, usize)> {
    let ledger = lab.ledger();
    let all = left(&*held(&lab.session), &lab.homes, &ledger);
    all.into_iter().collect()
}

/// As the person lets them go on in the settings of the plugin, or in the card of a place.
fn goes_on(lab: &Lab, mirror: Option<&str>, place: Option<&str>) {
    let mut asked = serde_json::json!({ "paused": false });
    for (name, what) in [("mirror", mirror), ("place", place)] {
        if let Some(what) = what {
            asked[name] = what.into();
        }
    }
    let asked = serde_json::from_value(asked).unwrap();
    pause(&lab.session, &next(), &asked, Who::Person).unwrap();
    let let_go = LetGo { mirror, place };
    resumed_in(&held(&lab.session), &lab.homes, &machine(), &let_go).unwrap();
}

#[test]
fn let_go_on_in_the_mirrors_turns_its_switch_back_on_once_nothing_it_stopped_is_left() {
    let lab = from_1_61();
    assert_eq!(lab.goes(), Crossed::Settled);
    lab.mirrors();
    turn(&lab, Some("copilot"), false);
    lab.mirrors();
    assert_eq!(still(&lab), [], "all of it is, as the switch says");
    goes_on(&lab, Some("copilot-main"), None);
    lab.mirrors();
    assert!(matches!(still(&lab)[..], [("copilot", 1..)]));
    assert!(!lab.ledger().syncs("copilot"), "the rest is still stopped");

    goes_on(&lab, None, Some("copilot"));
    lab.mirrors();
    assert!(lab.ledger().syncs("copilot"));
    assert_eq!(still(&lab), []);
    lab.types("Be brief.", "Be briefer.");
    lab.mirrors();
    let says = lab.says(".copilot/copilot-instructions.md").unwrap();
    assert!(says.contains("Be briefer."));
}

#[test]
fn the_switch_of_all_goes_back_on_with_the_last_of_the_mirrors_and_leaves_no_other_off() {
    let lab = from_1_61();
    assert_eq!(lab.goes(), Crossed::Settled);
    lab.mirrors();
    turn(&lab, None, false);
    lab.mirrors();
    let keys: Vec<String> = held(&lab.session)
        .state
        .mirrors()
        .map(|one| one.key.to_owned())
        .collect();
    let (last, rest) = keys.split_last().unwrap();
    for (many, key) in rest.iter().enumerate() {
        goes_on(&lab, Some(key), None);
        lab.mirrors();
        let all = still(&lab).into_iter().find(|(by, _)| by.is_empty());
        assert_eq!(all, Some(("", rest.len() - many)));
        assert!(!lab.ledger().syncs(""), "{last} is still stopped");
    }

    goes_on(&lab, Some(last), None);
    lab.mirrors();
    let ledger = lab.ledger();
    assert!(
        ["claude", "codex", "copilot"]
            .iter()
            .all(|one| ledger.syncs(one))
    );
}

#[test]
fn the_plugin_lets_nothing_go_on_that_a_switch_of_the_person_stops() {
    let lab = from_1_61();
    assert_eq!(lab.goes(), Crossed::Settled);
    lab.mirrors();
    turn(&lab, Some("copilot"), false);
    let off = |mirror, place| {
        let what = LetGo { mirror, place };
        off_by_switch_in(&held(&lab.session), &lab.homes, &machine(), &what).unwrap()
    };

    assert!(off(None, None) && off(None, Some("copilot")) && off(Some("copilot-main"), None));
    assert!(!off(Some("claude-main"), None) && !off(None, Some("claude")));

    turn(&lab, Some("copilot"), true);
    assert!(!off(None, None));
}

/// Copilot reads the shared folder, for Codex is not here yet.
fn with_no_codex() -> (Lab, PathBuf) {
    let mut room = room();
    let codex = room.home.join(".codex");
    std::fs::remove_dir_all(&codex).unwrap();
    room.bring(&[".claude/CLAUDE.md"]);
    doc_here(&mut room, "global", Kind::Skill, "x/SKILL.md", "First.\n");
    let lab = Lab::of(room);
    lab.old_round();
    assert_eq!(lab.goes(), Crossed::Settled);
    lab.mirrors();
    (lab, codex)
}

fn skill_says(lab: &Lab, words: &str) -> bool {
    lab.says(SKILL).unwrap().contains(words)
}

#[test]
fn the_shared_folder_stands_still_only_while_whoever_reads_it_is_off() {
    let (lab, codex) = with_no_codex();
    turn(&lab, Some("copilot"), false);
    lab.types("First.", "Second.");
    lab.mirrors();
    assert!(skill_says(&lab, "First."));

    std::fs::create_dir_all(&codex).unwrap();
    lab.mirrors();
    assert!(skill_says(&lab, "Second."));
    assert!(lab.ledger().syncs("codex") && !lab.ledger().syncs("copilot"));

    std::fs::remove_dir_all(&codex).unwrap();
    lab.types("Second.", "Third.");
    lab.mirrors();
    assert!(skill_says(&lab, "Second."));

    std::fs::create_dir_all(&codex).unwrap();
    turn(&lab, Some("copilot"), true);
    lab.mirrors();
    assert!(
        skill_says(&lab, "Third."),
        "turned on before any round saw it"
    );
    assert!(lab.ledger().syncs("codex") && lab.ledger().syncs("copilot"));
}

#[test]
fn let_go_on_in_the_shared_folder_leaves_off_none_that_comes_later() {
    let (lab, codex) = with_no_codex();
    let asked = serde_json::json!({ "paused": true, "place": "agents" });
    let asked = serde_json::from_value(asked).unwrap();
    pause(&lab.session, &next(), &asked, Who::Person).unwrap();
    lab.mirrors();
    assert!(!lab.ledger().syncs("codex"));

    goes_on(&lab, None, Some("agents"));
    lab.mirrors();
    assert!(lab.ledger().syncs("codex") && lab.ledger().syncs("copilot"));

    std::fs::create_dir_all(&codex).unwrap();
    lab.types("First.", "Second.");
    lab.mirrors();
    assert!(skill_says(&lab, "Second."));
}
