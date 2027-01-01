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
    let record = newer(writer());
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
    let record = newer(writer());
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
    let record = newer(only(home));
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

#[test]
fn with_the_agents_off_a_note_is_not_left_on_a_task_moved_out_of_reach_meanwhile() {
    let (_tmp, session, home) = unseated();
    let work = Ulid::generate();
    let d = ListAdd {
        name: "Work".into(),
        order: "a1".into(),
        color: None,
    };
    by_person(&session, Op::ListAdd { id: work, d });
    let task = Ulid::generate();
    let mut d = tisty_core::event::TaskAdd::new("water", "a0");
    d.list = Some(home);
    d.for_person = true;
    by_person(&session, Op::TaskAdd { id: task, d });
    let paths = held(&session).paths.clone();
    let moved = std::cell::Cell::new(false);
    let stopped = || {
        if !moved.replace(true) {
            let beside = tisty_core::DeviceId("dev_elsewhere".into());
            let mut beside = Store::open(paths.store(), beside).unwrap();
            let d = tisty_core::event::TaskMove {
                list: Some(Some(work)),
                ..Default::default()
            };
            beside.append(Op::TaskMove { id: task, d }).unwrap();
        }
        false
    };

    let args = json!({"task": task.to_string(), "text": "noted"});
    let said = call(
        &session,
        &passing(&newer(only(home))),
        Method::TasksAddNote,
        &args,
        &stopped,
    );

    assert!(moved.get());
    assert_eq!(said.err().map(|one| one.why), Some(Refused::Missing));
    let state = State::replay(&logged(&session));
    assert!(state.tasks[&task].log.is_empty());
}

#[test]
fn with_the_agents_off_one_made_for_the_first_minor_is_told_so_and_writes_nothing() {
    let (_tmp, session, _) = unseated();
    let before = events(&session);

    let said = asked_of(
        &session,
        &writer(),
        Method::TasksCreate,
        json!({"title": "water"}),
    );

    assert_eq!(said, Err(Refused::AgentsOff));
    assert_eq!(events(&session), before);
}

#[test]
fn with_the_agents_off_a_new_task_still_keeps_its_priority_its_tags_and_its_reminders() {
    let (_tmp, session, _) = unseated();
    let record = ringing(writer());
    let args = json!({
        "title": "water",
        "priority": "do",
        "tags": ["plants", "plants"],
        "reminders": ["2026-12-24T09:00", "2026-12-21T09:00"],
    });

    let made = asked_of(&session, &record, Method::TasksCreate, args).unwrap();

    let id: TaskId = made["id"].as_str().unwrap().parse().unwrap();
    let task = &State::replay(&logged(&session)).tasks[&id];
    assert_eq!(task.priority, tisty_core::model::Priority::Do);
    assert_eq!(task.tags, [tisty_core::model::Tag::new("plants").unwrap()]);
    let rings: Vec<String> = task
        .reminders
        .iter()
        .map(|one| one.at.to_string())
        .collect();
    assert_eq!(rings, ["2026-12-21T09:00:00", "2026-12-24T09:00:00"]);
}
