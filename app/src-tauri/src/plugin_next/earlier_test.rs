use serde_json::json;
use tisty_core::agents::{HookYes, Ledger};

use super::*;
use crate::answers::hooks_original::tests::{Set, registered, set, stuck_out, take};
use crate::wiring::{hooks::Kind, user_hooks};

const ID: &str = "kanban-board";
const NAME: &str = "guard.sh";
const GONE: &str = "00000000-1111-2222-3333-444444444444";

fn record(granted: &[&str]) -> Installed {
    let held: Vec<Value> = granted
        .iter()
        .map(|id| json!({ "id": id, "required": false, "reach": "everything" }))
        .collect();
    let record = json!({
        "id": ID, "name": "Kanban", "version": "1.0.0", "api": "1.1.0",
        "print": "abc", "provenance": "reviewed", "declared": held, "granted": held,
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}

fn data(set: &Set) -> &Path {
    set.room.session.paths.data()
}

fn asks_as(set: &Set, granted: &[&str], args: Value) -> Result<(Question, Sheet), Fault> {
    let place = Some(&set.place);
    question(data(set), (&record(granted), "main"), read(&args)?, place)
}

fn asks(set: &Set, replaced: bool) -> Result<(Question, Sheet), Fault> {
    asks_as(
        set,
        &[KEEP],
        json!({ "scripts": [NAME], "replaced": replaced }),
    )
}

fn says_yes(set: &Set, question: &Question) -> Answer<Done> {
    let places = question.all.iter().map(|(one, _)| match one.which.distro {
        Some(_) => hooks::place_of(&one.which),
        None => Ok(Some(set.place.clone())),
    });
    done(data(set), question, places.collect())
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
    let (question, sheet) = asks(&set, false).unwrap();

    let one = &sheet.scripts[0];
    assert_eq!((one.name.as_str(), one.unread), (NAME, false));
    let [calls] = one.files.as_slice() else {
        panic!("{:?}", one.files)
    };
    assert_eq!(calls.at, set.settings.display().to_string());
    assert!(calls.commands[0].contains(&format!("run-hook --name {NAME}")));
    assert!(one.returns[0].raw.contains("bash ~/.claude/hooks/guard.sh"));
    assert_ne!(one.programs, Vec::<String>::new());

    let done = says_yes(&set, &question).unwrap();
    assert!(done.items[0].dropped && done.left.is_empty());
    let now = settings(&set);
    assert!(now.contains("bash ~/.claude/hooks/guard.sh") && !now.contains("run-hook"));
    assert_eq!(ledger(&set).hook_yes(&set.file), None);
    assert!(std::fs::read_dir(&copies).unwrap().next().is_none());
    assert_eq!(asks(&set, false).unwrap_err(), Refused::Missing);
}

#[test]
fn one_already_replaced_leaves_only_its_yes_and_never_while_something_calls_it() {
    let set = before();
    let kept = || -> Value {
        let mut all = serde_json::to_value(ledger(&set)).unwrap();
        all["hooks"] = Value::Null;
        all
    };
    let (was, file) = (kept(), settings(&set));
    assert_eq!(asks(&set, true).unwrap_err(), Refused::Unfit);
    assert_eq!((settings(&set), kept()), (file, was.clone()));

    entry_gone(&set);
    let file = settings(&set);
    let (question, sheet) = asks(&set, true).unwrap();
    assert!(sheet.scripts[0].returns.is_empty());
    let done = says_yes(&set, &question).unwrap();
    assert!(done.items[0].dropped && done.left.is_empty());
    assert_eq!(ledger(&set).hook_yes(&set.file), None);
    // What Tisty took out of that file stays remembered, for the day the new one goes.
    assert!(
        ledger(&set).brought(&set.file).unwrap().from[0]
            .taken
            .is_some()
    );
    assert_eq!((settings(&set), kept()), (file, was));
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
        let (question, _) = asks(&set, false).unwrap();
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
    let (question, _) = asks(&set, false).unwrap();
    let done = says_yes(&set, &question).unwrap();
    assert!(!done.items[0].dropped);
    assert_eq!(done.left, [NAME]);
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
    assert_eq!(asks(&set, true).unwrap_err(), Refused::Unfit);

    let (question, sheet) = asks(&set, false).unwrap();
    let at = set.settings.display().to_string();
    assert_eq!(sheet.scripts[0].files[0].at, at);
    let done = says_yes(&set, &question).unwrap();
    assert!(!done.items[0].dropped);
    assert_eq!(done.left, [at]);
    assert_eq!(settings(&set), by_hand.to_string());
    assert!(ledger(&set).hook_yes(&set.file).is_some());
}

#[test]
fn one_whose_files_do_not_read_as_they_are_stays() {
    let set = before();
    let broken = settings(&set).replacen('{', "{ \"x\": 1 ", 1);
    std::fs::write(&set.settings, &broken).unwrap();
    assert_eq!(asks(&set, true).unwrap_err(), Refused::Unfit);
    let (question, sheet) = asks(&set, false).unwrap();
    assert!(sheet.scripts[0].unread);
    assert_eq!(says_yes(&set, &question).unwrap().left, [NAME]);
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

    assert_eq!(asks(&set, true).unwrap_err(), Refused::Unfit);
    let (question, sheet) = asks(&set, false).unwrap();
    assert!(sheet.scripts[0].unread);
    let done = says_yes(&set, &question).unwrap();
    assert_eq!(done.left, [NAME]);
    assert_eq!(settings(&set), file);
}

#[test]
fn one_of_a_distro_is_told_only_with_its_permission_and_goes_alone() {
    let set = before();
    let yes = ledger(&set).hook_yes(&set.file).cloned().unwrap();
    let there = || Ledger::of_distro(data(&set), &agents_sync::here(), GONE).unwrap();
    let mut far = there();
    far.register_hook("doc", yes);
    far.keep(data(&set)).unwrap();
    let id = format!("{GONE}/{NAME}");

    let named = |distros| -> Vec<String> {
        let all = cards(data(&set), distros).into_iter();
        all.map(|one| one.earlier).collect()
    };
    assert_eq!(named(false), [NAME]);
    assert_eq!(named(true), [NAME, &id]);
    let args = json!({ "scripts": [id] });
    let shut = asks_as(&set, &[KEEP], args.clone()).unwrap_err();
    assert_eq!(shut.why.word(), "denied");

    let (question, sheet) = asks_as(&set, &[KEEP, WSL], args).unwrap();
    assert!(sheet.scripts[0].gone);
    let done = says_yes(&set, &question).unwrap();
    assert!(done.items[0].dropped, "{done:?}");
    assert_eq!(there().hooks().count(), 0);
    assert!(ledger(&set).hook_yes(&set.file).is_some());
    assert!(settings(&set).contains("run-hook"));
}

#[test]
fn a_list_with_none_or_one_twice_is_no_question() {
    let set = before();
    for scripts in [json!([]), json!([NAME, NAME])] {
        let refused = asks_as(&set, &[KEEP], json!({ "scripts": scripts })).unwrap_err();
        assert_eq!(refused.why, Refused::Invalid);
    }
    let other = asks_as(&set, &[KEEP], json!({ "scripts": [NAME, "other.sh"] }));
    assert_eq!(other.unwrap_err(), Refused::Missing);
}

#[test]
fn a_question_is_answered_once_in_its_window_and_by_a_plugin_that_still_may() {
    let set = before();
    let (question, sheet) = asks(&set, false).unwrap();
    let put = || drop(asking().insert(ID.to_owned(), question.clone()));
    let said = |now, ticket: &str, window: &str| taken(now, (ID, ticket, window)).is_ok();
    let may = || Some(record(&[KEEP]));
    put();
    assert!(!said(may(), "another", "main"));
    assert!(!said(may(), &sheet.ticket, "popup"));
    assert!(said(may(), &sheet.ticket, "main"));
    assert!(!said(may(), &sheet.ticket, "main"));
    for now in [None, Some(record(&["docs.read"]))] {
        put();
        assert!(!said(now, &sheet.ticket, "main"));
    }
}

// In a distro of this computer, by the id whoever runs these gives.
#[test]
fn in_a_distro_that_runs_one_goes_only_once_nothing_there_calls_it() {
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
    let ends = |replaced: bool| {
        let args = json!({ "scripts": [which.said()], "replaced": replaced });
        let (question, _) = asks_as(&set, &[KEEP, WSL], args).unwrap();
        says_yes(&set, &question).unwrap()
    };

    let stays = ends(true);
    assert_eq!(stays.left, [at.display().to_string()]);
    assert_eq!(std::fs::read_to_string(&at).unwrap(), calls);
    assert_eq!(there().hooks().count(), 1);

    let goes = ends(false);
    assert!(goes.items[0].dropped, "{goes:?}");
    let now = std::fs::read_to_string(&at).unwrap_or_default();
    assert!(!now.contains("run-hook"), "{now}");
    assert_eq!(there().hooks().count(), 0);
}
