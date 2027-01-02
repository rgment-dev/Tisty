use super::*;

fn noting(said: &Arc<Mutex<Vec<&'static str>>>, word: &'static str) -> Call {
    let said = Arc::clone(said);
    Box::new(move || said.lock().unwrap().push(word))
}

#[test]
fn keeps_what_is_asked_while_starting_and_answers_it_in_order() {
    let starting = Starting::default();
    let said = Arc::new(Mutex::new(Vec::new()));
    assert!(!starting.over());
    assert!(starting.keep(noting(&said, "snapshot")).is_none());
    assert!(starting.keep(noting(&said, "locale")).is_none());
    assert!(said.lock().unwrap().is_empty());

    starting.finish();
    assert_eq!(*said.lock().unwrap(), ["snapshot", "locale"]);
    assert!(starting.over());
}

#[test]
fn answers_what_is_asked_while_the_kept_calls_run_after_them() {
    let starting = Arc::new(Starting::default());
    let said = Arc::new(Mutex::new(Vec::new()));
    let again = Arc::clone(&starting);
    let late = Arc::clone(&said);
    starting.keep(Box::new(move || {
        late.lock().unwrap().push("settle_in");
        let kept = again.keep(noting(&late, "snapshot"));
        assert!(
            kept.is_none(),
            "a call asked during the drain waits its turn"
        );
    }));
    starting.keep(noting(&said, "locale"));

    starting.finish();
    assert_eq!(*said.lock().unwrap(), ["settle_in", "locale", "snapshot"]);
}

#[test]
fn gives_back_what_is_asked_once_the_start_is_over() {
    let starting = Starting::default();
    starting.finish();
    let said = Arc::new(Mutex::new(Vec::new()));
    let now = starting.keep(noting(&said, "snapshot"));

    now.expect("a call after the start runs at once")();
    assert_eq!(*said.lock().unwrap(), ["snapshot"]);
}

#[test]
fn while_the_store_moves_only_a_file_opened_on_its_own_is_answered() {
    let starting = Starting::default();
    for window in ["main", "quick", "view-1"] {
        assert!(starting.holds(window), "{window}");
    }

    starting.takes_long();
    assert!(starting.holds("main"));
    assert!(starting.holds("quick"));
    assert!(!starting.holds("view-1"));

    starting.finish();
    assert!(!starting.holds("main"));
    assert!(!starting.holds("quick"));
}

#[test]
fn the_start_never_waits_on_the_windows_thread_for_the_session_it_has_just_shared() {
    let opened = include_str!("lib.rs")
        .split("pub(crate) fn opened(")
        .nth(1)
        .and_then(|rest| rest.split("\nfn window_event(").next())
        .unwrap();
    let (before, after) = opened
        .split_once("app.manage(Mutex::new(session));")
        .unwrap();
    assert!(before.contains("session.config.guide_sowing"));
    assert!(after.contains("finish_guide("));

    let finishing = include_str!("answers/settings.rs")
        .split("fn finish_guide(")
        .nth(1)
        .and_then(|rest| rest.split("async move").next())
        .unwrap();
    for here in [after, finishing] {
        assert!(!here.contains("held(") && !here.contains("Mutex<Session>"));
    }
}

#[test]
fn a_start_out_of_sight_remembers_that_the_person_asked_for_the_window() {
    let starting = Starting::default();
    assert!(!starting.called());
    starting.call();
    assert!(starting.called());
}

#[test]
fn a_window_that_closes_while_it_starts_asks_only_for_what_is_there_from_the_beginning() {
    let (before, after) = include_str!("lib.rs")
        .split_once("\npub fn run() {")
        .unwrap();
    let hears = before.split("WindowEvent::Destroyed = event {").nth(1);
    let gone = hears.and_then(|rest| rest.split("\n    }\n").next());
    let asked: Vec<&str> = gone
        .unwrap()
        .split(".state::<")
        .skip(1)
        .filter_map(|rest| rest.split(">()").next())
        .collect();
    let begins = [after, include_str!("plugins/running/frame.rs")];
    assert!(!asked.is_empty());
    for one in asked {
        let there = format!("{one}::default())");
        assert!(begins.iter().any(|all| all.contains(&there)), "{one}");
    }
}
