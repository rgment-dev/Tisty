use std::path::Path;

use serde_json::json;
use tisty_core::agents::hooks_went::{Ground, Plugin};
use tisty_core::agents::{HookYes, Ledger};
use tisty_core::event::Thing;
use tisty_core::model::DocId;

use super::*;
use crate::answers::hooks_original::tests::{Set, registered, set, stuck_out, take};
use crate::wiring::{hooks::Kind, user_hooks};

const NAME: &str = "guard.sh";
const GONE: &str = "00000000-1111-2222-3333-444444444444";

fn paths(set: &Set) -> &Paths {
    &set.room.session.paths
}

fn data(set: &Set) -> &Path {
    paths(set).data()
}

fn asks(set: &Set, earlier: &str) -> Option<Question> {
    question(paths(set), &Which::read(earlier), Some(&set.place))
}

fn asked(set: &Set) -> Question {
    asks(set, NAME).unwrap()
}

fn says_yes(set: &Set, question: &Question) -> Answer<Vec<String>> {
    let place = match question.one.which.distro {
        Some(_) => hooks::place_of(&question.one.which),
        None => Ok(Some(set.place.clone())),
    };
    done(paths(set), question, place)
}

fn ledger(set: &Set) -> Ledger {
    Ledger::open(data(set), &agents_sync::here())
}

fn settings(set: &Set) -> String {
    std::fs::read_to_string(&set.settings).unwrap()
}

fn before() -> Set {
    let mut set = set();
    registered(&mut set);
    take(&set);
    assert!(settings(&set).contains("run-hook"));
    set
}

fn entry_gone(set: &Set) {
    user_hooks::unregister(&set.place, NAME, &["claude-code".to_owned()]).unwrap();
    assert!(!settings(set).contains("run-hook"));
}

#[test]
fn one_goes_with_what_calls_it_and_what_the_person_had_comes_back() {
    let set = before();
    let copies = ledger(&set).scripts(data(&set));
    assert!(std::fs::read_dir(&copies).unwrap().next().is_some());
    let question = asked(&set);

    let one = &question.was;
    assert_eq!((one.name.as_str(), one.unread), (NAME, false));
    let [calls] = one.files.as_slice() else {
        panic!("{:?}", one.files)
    };
    assert_eq!(calls.at, set.settings.display().to_string());
    assert!(calls.commands[0].contains(&format!("run-hook --name {NAME}")));
    assert!(one.returns[0].raw.contains("bash ~/.claude/hooks/guard.sh"));
    assert_ne!(one.programs, Vec::<String>::new());

    assert_eq!(says_yes(&set, &question).unwrap(), Vec::<String>::new());
    let now = settings(&set);
    assert!(now.contains("bash ~/.claude/hooks/guard.sh") && !now.contains("run-hook"));
    assert_eq!(ledger(&set).hook_yes(&set.file), None);
    assert!(std::fs::read_dir(&copies).unwrap().next().is_none());
    assert!(asks(&set, NAME).is_none());
}

#[test]
fn a_yes_to_what_changed_since_it_was_shown_does_nothing() {
    let set = before();
    let changes: [&dyn Fn(); 2] = [
        &|| {
            let mut kept = ledger(&set);
            let yes = kept.hook_yes(&set.file).cloned().unwrap();
            let other = HookYes { timeout: 7, ..yes };
            kept.register_hook(&set.file, other);
            kept.keep(data(&set)).unwrap();
        },
        &|| entry_gone(&set),
    ];
    for change in changes {
        let question = asked(&set);
        change();
        let file = settings(&set);
        let refused = says_yes(&set, &question).unwrap_err();
        assert_eq!(refused.code, "earlierChanged");
        assert_eq!(settings(&set), file);
        assert!(ledger(&set).hook_yes(&set.file).is_some());
    }
}

#[test]
fn one_that_cannot_go_whole_stays_whole_and_is_told() {
    let set = before();
    stuck_out(&set);
    let file = settings(&set);
    assert_eq!(says_yes(&set, &asked(&set)).unwrap(), [NAME]);
    assert_eq!(settings(&set), file);
    assert!(ledger(&set).hook_yes(&set.file).is_some());
}

#[test]
fn a_call_the_person_wrapped_by_hand_keeps_the_approval() {
    let set = before();
    let mine = "/opt/tisty run-hook --name guard.sh --agent claude-code";
    entry_gone(&set);
    let by_hand = json!({ "hooks": { "PreToolUse": [{ "matcher": "Bash", "hooks": [
        { "type": "command", "command": format!("cd sub && {mine} | tee log") },
    ] }] } });
    std::fs::write(&set.settings, by_hand.to_string()).unwrap();

    let question = asked(&set);
    let at = set.settings.display().to_string();
    assert_eq!(question.was.files[0].at, at);
    assert_eq!(says_yes(&set, &question).unwrap(), [at]);
    assert_eq!(settings(&set), by_hand.to_string());
    assert!(ledger(&set).hook_yes(&set.file).is_some());
}

#[test]
fn one_whose_files_do_not_read_as_they_are_stays() {
    let set = before();
    let broken = settings(&set).replacen('{', "{ \"x\": 1 ", 1);
    std::fs::write(&set.settings, &broken).unwrap();
    let question = asked(&set);
    assert!(question.was.unread);
    assert_eq!(says_yes(&set, &question).unwrap(), [NAME]);
    assert_eq!(settings(&set), broken);
}

#[test]
fn one_of_an_agent_that_is_not_found_now_stays() {
    let set = before();
    let mut kept = ledger(&set);
    let mut yes = kept.hook_yes(&set.file).cloned().unwrap();
    yes.agents.push("copilot@away".to_owned());
    kept.register_hook(&set.file, yes);
    kept.keep(data(&set)).unwrap();
    let file = settings(&set);

    let question = asked(&set);
    assert!(question.was.unread);
    assert_eq!(says_yes(&set, &question).unwrap(), [NAME]);
    assert_eq!(settings(&set), file);
}

#[test]
fn one_of_a_distro_that_is_gone_is_told_apart_and_goes_alone() {
    let set = before();
    let yes = ledger(&set).hook_yes(&set.file).cloned().unwrap();
    let there = || Ledger::of_distro(data(&set), &agents_sync::here(), GONE).unwrap();
    let mut far = there();
    far.register_hook("doc", yes);
    far.keep(data(&set)).unwrap();
    let id = format!("{GONE}/{NAME}");

    let named: Vec<String> = seen(paths(&set))
        .into_iter()
        .map(|one| one.earlier)
        .collect();
    assert_eq!(named, [NAME, &id]);

    let question = asks(&set, &id).unwrap();
    assert!(question.was.gone);
    assert_eq!(says_yes(&set, &question).unwrap(), Vec::<String>::new());
    assert_eq!(there().hooks().count(), 0);
    assert!(ledger(&set).hook_yes(&set.file).is_some());
    assert!(settings(&set).contains("run-hook"));
}

#[test]
fn a_question_is_answered_once_by_its_own_ticket() {
    let set = before();
    assert!(asks(&set, "other.sh").is_none());
    let question = asked(&set);
    let ticket = question.ticket.clone();
    *asking() = Some(question);
    assert!(taken("another").is_none());
    assert!(taken(&ticket).is_some());
    assert!(taken(&ticket).is_none());
}

// In a distro of this computer, by the id whoever runs these gives.
#[test]
fn in_a_distro_that_runs_one_goes_with_what_calls_it_there() {
    let Some(id) = std::env::var("TISTY_WSL_ID")
        .ok()
        .and_then(|id| Ledger::distro_key(&id))
    else {
        return;
    };
    let set = before();
    let which = Which {
        distro: Some(id.clone()),
        name: NAME.to_owned(),
    };
    let place = hooks::place_of(&which).unwrap().unwrap();
    let yes = ledger(&set).hook_yes(&set.file).cloned().unwrap();
    let there = || Ledger::of_distro(data(&set), &agents_sync::here(), &id).unwrap();
    let mut far = there();
    far.register_hook("doc", yes.clone());
    far.keep(data(&set)).unwrap();
    let hook = user_hooks::Hook {
        name: NAME,
        event: tisty_core::agents::Event::read(&yes.event).unwrap(),
        tools: tisty_core::agents::Tools::read(&yes.tools).unwrap(),
        timeout: yes.timeout,
        wsl: Some(&id),
    };
    let calls = user_hooks::with(Kind::Claude, "{}", &place, &hook).unwrap();
    let at = place.home.join(".claude").join("settings.json");
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(&at, &calls).unwrap();
    let question = asks(&set, &which.said()).unwrap();
    assert_eq!(says_yes(&set, &question).unwrap(), Vec::<String>::new());
    let now = std::fs::read_to_string(&at).unwrap_or_default();
    assert!(!now.contains("run-hook"), "{now}");
    assert_eq!(there().hooks().count(), 0);
}

fn went_over(set: &Set) {
    let (data, here) = (data(set), agents_sync::here());
    let out = |_: &HookYes| false;
    let ground = Ground {
        data,
        home: &paths(set).plugins(),
        here: &here,
        plugin: Plugin::Keeps,
        out: Some(&out),
        took: &|_, _| Vec::new(),
    };
    let mut went = HooksWent::open(data, &here).unwrap();
    let of = Thing::Doc(DocId::from(7));
    went.go(&ground, &set.file, of).unwrap();
    went.agree(&ground);
}

#[test]
fn once_those_of_this_computer_went_over_one_of_a_distro_is_told_still_and_taken_out_here() {
    let set = before();
    let yes = ledger(&set).hook_yes(&set.file).cloned().unwrap();
    let there = || Ledger::of_distro(data(&set), &agents_sync::here(), GONE).unwrap();
    let mut far = there();
    far.register_hook("doc", yes.clone());
    far.keep(data(&set)).unwrap();
    let script = b"#!/bin/sh\nexit 0\n";
    let copies = there().scripts(data(&set));
    tisty_core::agents::keep_script(&copies, &yes, script).unwrap();
    let runs = || tisty_core::agents::script_kept(&copies, &yes).is_some();
    assert!(runs());

    went_over(&set);
    let id = format!("{GONE}/{NAME}");
    let named: Vec<_> = (seen(paths(&set)).into_iter())
        .map(|one| one.earlier)
        .collect();
    assert_eq!(named, std::slice::from_ref(&id));
    assert!(asks(&set, NAME).is_none());
    assert!(runs() && there().hook_yes("doc") == Some(&yes));

    let question = asks(&set, &id).unwrap();
    assert_eq!(says_yes(&set, &question).unwrap(), Vec::<String>::new());
    assert_eq!(there().hooks().count(), 0);
    assert!(!runs() && seen(paths(&set)).is_empty());
}
