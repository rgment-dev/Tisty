use super::*;

fn unseated() -> (tempfile::TempDir, Mutex<Session>, ListId) {
    let (tmp, paths) = stored();
    let (home, _) = seeded(&paths);
    let session = Mutex::new(Session::at(paths).unwrap());
    assert!(held(&session).seated_agent().is_none());
    (tmp, session, home)
}

fn logged(session: &Mutex<Session>) -> Vec<Event> {
    let paths = held(session).paths.clone();
    tisty_core::store::read_all(paths.store()).unwrap()
}

#[test]
fn with_the_agents_off_a_task_and_its_note_are_signed_by_the_persons_computer_for_the_plugin() {
    let (_tmp, session, _) = unseated();
    let record = writer();
    let person = held(&session).config.device_id.clone();
    let before = events(&session);

    let made = asked_of(
        &session,
        &record,
        Method::TasksCreate,
        json!({"title": "water", "steps": ["fill the can"]}),
    )
    .unwrap();
    let id: TaskId = made["id"].as_str().unwrap().parse().unwrap();
    asked_of(
        &session,
        &record,
        Method::TasksAddNote,
        json!({"task": id.to_string(), "text": "noted"}),
    )
    .unwrap();

    let all = logged(&session);
    let new: Vec<&Event> = all.iter().filter(|one| one.via.is_some()).collect();
    assert_eq!(all.len(), before + 3);
    assert_eq!(new.len(), 3, "{new:?}");
    let via = tisty_core::api::mcp::agent::through_plugin(&record.id);
    for one in new {
        assert_eq!(one.device, person);
        assert_eq!(one.via.as_ref(), Some(&via));
    }
    let task = &State::replay(&all).tasks[&id];
    assert!(task.for_person);
    assert_eq!(task.steps.len(), 1);
    assert_eq!(task.log.len(), 1);
    assert_eq!(held(&session).state.tasks[&id].log.len(), 1);
}

#[test]
fn with_the_agents_off_a_page_still_makes_only_one_task() {
    let (_tmp, session, _) = unseated();
    let record = writer();
    let source = "https://example.com/issues/1";

    let first = answer(&session, &record, source);
    let written = events(&session);
    let again = answer(&session, &record, source);

    assert_eq!(again.said["id"], first.said["id"]);
    assert_eq!(again.said["created"], json!(false));
    assert!(again.told.is_none());
    assert_eq!(events(&session), written);
}

#[test]
fn with_the_agents_off_a_permission_over_one_list_still_holds() {
    let (_tmp, session, home) = unseated();
    let record = only(home);
    let id = Ulid::generate();
    let d = ListAdd {
        name: "Work".into(),
        order: "a1".into(),
        color: None,
    };
    by_person(&session, Op::ListAdd { id, d });
    let before = events(&session);

    let other = json!({"title": "x", "list": id.to_string()});
    let none = json!({"title": "x"});
    assert_eq!(
        asked_of(&session, &record, Method::TasksCreate, other),
        Err(Refused::Missing)
    );
    assert_eq!(
        asked_of(&session, &record, Method::TasksCreate, none),
        Err(Refused::Invalid)
    );
    assert_eq!(events(&session), before);

    let inside = json!({"title": "x", "list": home.to_string()});
    asked_of(&session, &record, Method::TasksCreate, inside).unwrap();
}

#[test]
fn a_hundred_changes_pass_and_the_next_waits_until_the_while_is_past() {
    let mut pace = Pace::default();
    for turn in 0..MOST_CHANGED {
        assert_eq!(pace.turn("kanban-board"), None, "{turn}");
    }

    assert!(pace.turn("kanban-board").is_some());
    assert!(pace.turn("kanban-board").is_some());
    assert_eq!(pace.0["kanban-board"].len(), MOST_CHANGED);
    assert_eq!(pace.turn("other-board"), None);

    for at in pace.0.get_mut("kanban-board").unwrap() {
        *at = at.checked_sub(A_WHILE).unwrap();
    }
    assert_eq!(pace.turn("kanban-board"), None);
    assert_eq!(pace.0["kanban-board"].len(), 1);
}
