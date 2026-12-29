use super::*;
use tisty_core::event::ListAdd;

const NAMED: &str = "Captura 2026-11-29 a las 10.00";

fn opened(room: &std::path::Path) -> Session {
    let paths = tisty_core::Paths::new(room.join("data"), room.join("config"));
    Session::at(paths).unwrap()
}

fn carried(said: serde_json::Value) -> Option<Carried> {
    Some(serde_json::from_value(said).unwrap())
}

fn viewed(said: serde_json::Value) -> Option<View> {
    Some(serde_json::from_value(said).unwrap())
}

fn filing(
    session: &mut Session,
    text: &str,
    view: Option<View>,
    carried: Option<Carried>,
) -> Answer<Task> {
    filed(session, text, "es", view, None, None, carried)
}

fn listed(session: &mut Session, name: &str) -> ulid::Ulid {
    let id = ulid::Ulid::generate();
    let d = ListAdd {
        name: name.into(),
        order: "a0".into(),
        color: None,
    };
    session.commit_all(vec![Op::ListAdd { id, d }]).unwrap();
    id
}

#[test]
fn a_verbatim_title_that_looks_like_a_date_stays_whole_and_takes_the_days_date() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());

    let task = filing(
        &mut session,
        NAMED,
        viewed(serde_json::json!({ "window": "today" })),
        carried(serde_json::json!({ "verbatim": true })),
    )
    .unwrap();

    assert_eq!(task.title, NAMED);
    assert_eq!(task.date.unwrap().at.date(), today());
}

#[test]
fn a_verbatim_title_keeps_the_list_of_the_view() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let list = listed(&mut session, "Casa");

    let task = filing(
        &mut session,
        NAMED,
        viewed(serde_json::json!({ "list": list.to_string() })),
        carried(serde_json::json!({ "verbatim": true })),
    )
    .unwrap();

    assert_eq!(task.title, NAMED);
    assert_eq!(task.list, Some(list));
}

#[test]
fn without_verbatim_the_same_text_is_read_and_loses_its_date_words() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());

    let task = filing(&mut session, NAMED, None, None).unwrap();

    assert_ne!(task.title, NAMED);
    assert!(task.date.is_some());
}

#[test]
fn a_description_lands_trimmed_and_survives_a_reopen() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());

    let task = filing(
        &mut session,
        "informe",
        None,
        carried(serde_json::json!({ "described": "  ![a.png](a.png)\n\n[b.pdf](b.pdf)\n " })),
    )
    .unwrap();

    let body = "![a.png](a.png)\n\n[b.pdf](b.pdf)";
    assert_eq!(task.description.as_deref(), Some(body));
    drop(session);
    let again = opened(room.path());
    let stored = again.state.tasks.get(&task.id).unwrap();
    assert_eq!(stored.description.as_deref(), Some(body));
}

#[test]
fn a_description_over_the_limit_is_refused_and_no_task_is_made() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let huge = "x".repeat(tisty_core::state::WORDS_AT_MOST + 1);

    let refused = filing(
        &mut session,
        "informe",
        None,
        carried(serde_json::json!({ "described": huge })),
    )
    .unwrap_err();

    assert_eq!(refused.code, "textTooLong");
    assert!(session.state.tasks.is_empty());
}

#[test]
fn a_blank_description_adds_none() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());

    let task = filing(
        &mut session,
        "informe",
        None,
        carried(serde_json::json!({ "described": "  \n " })),
    )
    .unwrap();

    assert_eq!(task.description, None);
}

fn titled(session: &mut Session, title: &str) {
    session
        .commit(Op::TaskAdd {
            id: ulid::Ulid::generate(),
            d: tisty_core::event::TaskAdd::new(title, "a0"),
        })
        .unwrap();
}

#[test]
fn a_state_taken_before_a_commit_does_not_see_it_and_the_session_does() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    titled(&mut session, "before");
    let taken = session.state.clone();
    let before = taken.tasks.len();

    titled(&mut session, "after");

    assert_eq!(taken.tasks.len(), before);
    assert_eq!(session.state.tasks.len(), before + 1);
    assert!(!taken.tasks.values().any(|one| one.title == "after"));
    assert!(session.state.tasks.values().any(|one| one.title == "after"));
}

#[test]
fn a_state_taken_before_a_batch_does_not_see_it_either() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let taken = session.state.clone();

    session
        .commit_all(
            ["one", "two"]
                .into_iter()
                .map(|title| Op::TaskAdd {
                    id: ulid::Ulid::generate(),
                    d: tisty_core::event::TaskAdd::new(title, "a0"),
                })
                .collect(),
        )
        .unwrap();

    assert_eq!(taken.tasks.len(), 0);
    assert_eq!(session.state.tasks.len(), 2);
}

#[test]
fn a_photograph_after_a_commit_shows_the_new_task() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    titled(&mut session, "before");
    let session = Mutex::new(session);
    let mut clock = crate::clocking::Clock::start("snapshot");
    let (first, _) = photographed(&session, &mut clock, None).unwrap();
    assert!(first.tasks.iter().any(|one| one.title == "before"));
    assert!(!first.tasks.iter().any(|one| one.title == "after"));

    titled(&mut held(&session), "after");
    let (second, _) = photographed(&session, &mut clock, None).unwrap();

    assert!(second.tasks.iter().any(|one| one.title == "after"));
    assert!(first.tasks.iter().all(|one| one.title != "after"));
}

#[test]
fn a_capture_nobody_can_mend_keeps_its_words_as_they_were_written() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let text = " @mañana ";

    let (task, ops) = as_written(&session, text).unwrap();
    let task = kept(&mut session, task, ops, |_, _| panic!("it was filed")).unwrap();

    assert_eq!(task.title, text.trim());
    assert!(as_written(&session, "  ").is_err());
}

#[test]
fn a_refused_capture_hands_over_what_was_to_be_filed() {
    let room = tempfile::tempdir().unwrap();
    let mut session = opened(room.path());
    let (task, ops) = planned(
        &session,
        "pagar la luz mañana",
        "es",
        None,
        None,
        None,
        None,
    )
    .unwrap();
    let held = std::fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(
            session
                .paths
                .store()
                .join(&session.config.device_id.0)
                .join(".lock"),
        )
        .unwrap();
    held.lock().unwrap();
    let mut left = None;

    assert!(kept(&mut session, task, ops.clone(), |_, ops| left = Some(ops)).is_err());

    assert_eq!(left, Some(ops));
}

fn document(session: &mut Session, told: bool) -> String {
    let file = crate::answers::papers::made_with(session, None, None, "# Trip\n")
        .unwrap()
        .id;
    if told {
        let body = "# Trip\n\nAside.\n";
        tisty_core::docs::write(&session.paths.docs(), &file, body).unwrap();
        let talking = tisty_core::event::Whence::default().talking(true);
        session.words_from(talking, |now| now.retell(&file, body, None));
    }
    assert_eq!(session.state.talked_in(&file), told);
    file
}

#[test]
fn a_task_captured_in_a_document_an_agent_told_is_marked_and_in_any_other_is_not() {
    for told in [true, false] {
        let room = tempfile::tempdir().unwrap();
        let mut session = opened(room.path());
        let file = document(&mut session, told);
        let born = serde_json::from_value(serde_json::json!({ "doc": file, "before": "# Trip\n" }))
            .unwrap();

        let task = filed(
            &mut session,
            "book the train",
            "en",
            None,
            None,
            Some(born),
            None,
        )
        .unwrap();

        assert!(task.source.as_deref().unwrap().starts_with(&file));
        let expected: Vec<_> = if told { vec![task.id] } else { Vec::new() };
        assert_eq!(task.talked.into_iter().collect::<Vec<_>>(), expected);
    }
}
