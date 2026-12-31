use tisty_core::model::Status;

use super::*;

impl Room {
    fn undo(&self, said: Tended) -> crate::Answer<()> {
        let (_, back) = said.told.expect("nothing was told");
        back.taken(&self.session)
    }

    fn refused_undo(&self, said: Tended) {
        let before = self.written();
        let refused = self.undo(said).expect_err("it was undone");
        assert_eq!(refused.code, "undoGone");
        assert_eq!(self.written(), before, "a refused undo wrote");
    }

    fn says(&self, task: TaskId, d: TaskPatch) {
        self.commit(Op::TaskUpdate { id: task, d });
    }
}

fn everything(room: &Room) -> (TaskId, ListId, Vec<StepId>, Value) {
    let home = room.list("Home");
    let work = room.list("Work");
    let task = room.task("Paint the hall", Some(home));
    let steps = room.steps(task, &["Buy paint", "Sand", "Tape", "Clean"]);
    room.tick(task, steps[2]);
    room.tick(task, steps[3]);
    room.changed(
        task,
        json!({
            "day": "2031-03-01", "deadline": "2031-03-09", "priority": "minor",
            "reminders": ["2031-03-01T08:00"], "addTags": ["house"],
        }),
    );
    let asked = json!({
        "title": "Paint the stairs", "day": null, "deadline": "2031-04-09", "priority": "do",
        "reminders": [], "addTags": ["paint"], "removeTags": ["house"], "list": work.to_string(),
        "steps": [
            {"text": "Open a window", "done": true},
            {"id": steps[0].to_string(), "text": "Buy white paint"},
            {"id": steps[1].to_string(), "done": true},
            {"id": steps[2].to_string(), "done": false},
            {"id": steps[3].to_string(), "remove": true},
        ],
    });
    (task, work, steps, asked)
}

fn shape(task: &Task) -> impl PartialEq + std::fmt::Debug {
    let steps: Vec<(StepId, String, bool, String)> = task
        .steps
        .iter()
        .map(|one| (one.id, one.text.clone(), one.done, one.order.clone()))
        .collect();
    (
        task.title.clone(),
        task.date.clone(),
        task.deadline.clone(),
        task.priority,
        task.reminders.clone(),
        task.tags.clone(),
        task.list,
        steps,
    )
}

#[test]
fn undoing_a_change_takes_back_every_field_and_step_it_touched() {
    let room = room();
    let (task, _, _, asked) = everything(&room);
    let was = room.now(task);
    let said = room.changed(task, asked);
    assert_ne!(shape(&room.now(task)), shape(&was));

    room.undo(said).unwrap();

    assert_eq!(shape(&room.now(task)), shape(&was));
    assert_eq!(shape(&room.on_disk(task)), shape(&was));
}

#[test]
fn what_the_person_did_with_a_click_right_before_is_no_news_to_them() {
    let room = room();
    let task = room.task("Paint the hall", None);

    let mut clicked = room.changed(task, json!({"title": "Paint the stairs"}));
    assert!(clicked.news(true).is_none());
    assert_eq!(clicked.things, [task]);

    let mut by_itself = room.changed(task, json!({"title": "Paint the door"}));
    assert!(by_itself.news(false).is_some());
}

#[test]
fn a_field_the_person_changed_since_stays_and_the_rest_goes_back() {
    let room = room();
    let (task, _, steps, asked) = everything(&room);
    let was = room.now(task);
    let said = room.changed(task, asked);
    room.says(
        task,
        TaskPatch {
            title: Some("My own title".into()),
            priority: Some(Priority::Delegate),
            ..TaskPatch::default()
        },
    );
    room.commit(Op::StepText {
        id: task,
        d: tisty_core::event::StepText {
            step: steps[0],
            text: "My own paint".into(),
        },
    });

    room.undo(said).unwrap();

    let is = room.on_disk(task);
    assert_eq!(is.title, "My own title");
    assert_eq!(is.priority, Priority::Delegate);
    assert_eq!(is.steps[0].text, "My own paint");
    assert_eq!(is.date, was.date);
    assert_eq!(is.deadline, was.deadline);
    assert_eq!(is.tags, was.tags);
    assert_eq!(is.reminders, was.reminders);
    assert_eq!(is.list, was.list);
    assert_eq!(texts(&is)[1..], texts(&was)[1..]);
}

#[test]
fn tags_the_person_put_on_since_stay_when_the_plugins_go_back() {
    let room = room();
    let task = room.task("Paint the hall", None);
    room.changed(task, json!({"addTags": ["house"]}));
    let said = room.changed(task, json!({"addTags": ["paint"], "removeTags": ["house"]}));
    room.changed(task, json!({"addTags": ["mine"]}));

    room.undo(said).unwrap();

    let mut tags: Vec<String> = room
        .on_disk(task)
        .tags
        .iter()
        .map(|tag| tag.as_str().to_owned())
        .collect();
    tags.sort();
    assert_eq!(tags, ["house", "mine"]);
}

#[test]
fn a_list_archived_since_is_not_gone_back_to() {
    let room = room();
    let home = room.list("Home");
    let task = room.task("Paint the hall", Some(home));
    let said = room.changed(task, json!({"title": "New", "list": null}));
    room.commit(Op::ListArchive { id: home });

    room.undo(said).unwrap();

    let is = room.on_disk(task);
    assert_eq!((is.title.as_str(), is.list), ("Paint the hall", None));
}

#[test]
fn an_undo_with_nothing_left_to_give_back_is_gone() {
    let room = room();
    let task = room.task("Paint the hall", None);
    let said = room.changed(task, json!({"title": "New"}));
    room.says(
        task,
        TaskPatch {
            title: Some("My own title".into()),
            ..TaskPatch::default()
        },
    );

    room.refused_undo(said);
}

#[test]
fn a_change_to_a_task_closed_or_taken_away_since_is_not_undone() {
    let room = room();
    let closed = room.task("Closed", None);
    let hidden = room.task("Hidden", None);
    let dropped = room.task("Dropped", None);
    let said: Vec<Tended> = [closed, hidden, dropped]
        .into_iter()
        .map(|task| room.changed(task, json!({"title": "New"})))
        .collect();
    room.commit(Op::TaskDone {
        id: closed,
        filled: false,
    });
    room.commit(Op::TaskHide { id: hidden });
    room.commit(Op::TaskDrop { id: dropped });

    for one in said {
        room.refused_undo(one);
    }
}

#[test]
fn undoing_brings_a_step_that_was_ticked_back_ticked_in_the_page_too() {
    let room = room();
    let task = room.task("Paint the hall", None);
    let step = room.steps(task, &["Sand"])[0];
    room.tick(task, step);
    let file = crate::answers::task_docs::making(
        &room.session,
        task.to_string(),
        Some("Mine.\n\n- [x] Sand\n".to_owned()),
    )
    .unwrap()
    .file;
    let said = room.changed(
        task,
        json!({"steps": [{"id": step.to_string(), "remove": true}]}),
    );
    let body = || tisty_core::docs::read(&room.paths().docs(), &file).unwrap();
    assert!(!body().contains("Sand"), "{}", body());

    room.undo(said).unwrap();

    assert_eq!(texts(&room.on_disk(task)), [("Sand", true)]);
    assert_eq!(room.on_disk(task).steps[0].id, step);
    assert!(body().contains("- [x] Sand"), "{}", body());
    assert!(body().contains("Mine."), "{}", body());
}

#[test]
fn undoing_a_close_opens_the_task_and_takes_back_the_next_one_nobody_touched() {
    let room = room();
    let task = room.repeating("Water the plants");
    let said = room
        .close(&closer(), json!({"id": task.to_string()}))
        .ok()
        .unwrap();
    let next = said.things[1];

    room.undo(said).unwrap();

    assert_eq!(room.on_disk(task).status, Status::Open);
    assert!(!State::replay(&room.events()).tasks.contains_key(&next));
}

#[test]
fn undoing_a_close_keeps_the_next_one_somebody_wrote_on() {
    let room = room();
    let task = room.repeating("Water the plants");
    let said = room
        .close(&closer(), json!({"id": task.to_string()}))
        .ok()
        .unwrap();
    let next = said.things[1];
    room.steps(next, &["Mine"]);
    let d = StepRef {
        step: room.now(next).steps[0].id,
    };
    room.commit(Op::StepDone { id: next, d });

    room.undo(said).unwrap();

    assert_eq!(room.on_disk(task).status, Status::Open);
    assert!(room.on_disk(next).is_open());
}

#[test]
fn undoing_a_reopening_closes_the_task_again() {
    let room = room();
    let task = room.task("Water the plants", None);
    room.commit(Op::TaskDone {
        id: task,
        filled: false,
    });
    let said = room
        .close(&closer(), json!({"id": task.to_string(), "reopen": true}))
        .ok()
        .unwrap();

    room.undo(said).unwrap();

    assert_eq!(room.on_disk(task).status, Status::Done);
}

#[test]
fn a_close_the_person_made_after_opening_it_again_is_not_undone() {
    let room = room();
    let task = room.task("Water the plants", None);
    let said = room
        .close(&closer(), json!({"id": task.to_string()}))
        .ok()
        .unwrap();
    room.commit(Op::TaskReopen { id: task });
    std::thread::sleep(std::time::Duration::from_millis(20));
    room.commit(Op::TaskDone {
        id: task,
        filled: false,
    });

    room.refused_undo(said);
    assert_eq!(room.on_disk(task).status, Status::Done);
}

#[test]
fn a_close_already_taken_back_by_the_person_is_not_undone() {
    let room = room();
    let task = room.task("Water the plants", None);
    let said = room
        .close(&closer(), json!({"id": task.to_string()}))
        .ok()
        .unwrap();
    room.commit(Op::TaskReopen { id: task });

    room.refused_undo(said);
}

#[test]
fn undoing_a_tick_sets_a_step_aside_again_with_why_who_and_when() {
    let room = room();
    let task = room.task("Paint the hall", None);
    let step = room.steps(task, &["Call the plumber"])[0];
    room.commit(Op::StepDrop {
        id: task,
        d: tisty_core::event::StepDrop::new(step, "a neighbour fixed it"),
    });
    let was = room.now(task).steps[0].clone();
    assert!(was.dropped.is_some());
    let said = room.changed(
        task,
        json!({"steps": [{"id": step.to_string(), "done": true}]}),
    );
    assert!(room.now(task).steps[0].dropped.is_none());

    room.undo(said).unwrap();

    let is = room.on_disk(task).steps[0].clone();
    assert!(!is.done);
    assert_eq!(is.dropped, was.dropped);
}

#[test]
fn undoing_a_close_keeps_the_next_one_that_was_renamed_moved_or_put_on_another_day() {
    let changes: [fn(&Room, TaskId); 3] = [
        |room, next| {
            let title = Some("Water the garden".into());
            room.says(
                next,
                TaskPatch {
                    title,
                    ..TaskPatch::default()
                },
            );
        },
        |room, next| {
            let date = Some(Some(day("2031-03-20")));
            room.says(
                next,
                TaskPatch {
                    date,
                    ..TaskPatch::default()
                },
            );
        },
        |room, next| {
            let list = Some(Some(room.list("Work")));
            let d = TaskMove {
                list,
                ..TaskMove::default()
            };
            room.commit(Op::TaskMove { id: next, d });
        },
    ];
    for change in changes {
        let room = room();
        let task = room.repeating("Water the plants");
        let args = json!({"id": task.to_string()});
        let said = room.close(&closer(), args).ok().unwrap();
        let next = said.things[1];
        change(&room, next);
        let was = room.on_disk(next);

        room.undo(said).unwrap();

        assert_eq!(room.on_disk(task).status, Status::Open);
        assert_eq!(room.on_disk(next), was);
    }
}

#[test]
fn undoing_a_close_an_opening_and_another_close_leaves_the_task_open() {
    let room = room();
    for task in [room.task("Paint", None), room.repeating("Water")] {
        let mut did = Vec::new();
        for reopen in [false, true, false, true, false] {
            let args = json!({"id": task.to_string(), "reopen": reopen});
            did.push(room.close(&closer(), args).ok().unwrap());
            std::thread::sleep(std::time::Duration::from_millis(3));
        }

        for one in did.into_iter().rev() {
            room.undo(one).unwrap();
        }

        assert!(room.on_disk(task).is_open());
        let state = State::replay(&room.events());
        assert!(!state.tasks.values().any(|one| one.after == Some(task)));
    }
}

#[test]
fn undoing_an_opening_gives_back_the_word_of_an_agent_and_the_next_turn_as_it_was() {
    let room = room();
    let task = room.repeating("Water the plants");
    room.steps(task, &["Fill the can"]);
    room.open_to_agents(task);
    room.by_agent(Op::TaskResolve {
        id: task,
        d: tisty_core::event::Resolve::new(Ulid::generate()),
    });
    let at = jiff::ZonedDateTime::now();
    tisty_session::tasks::complete(&mut *held(&room.session), task, &[], None, at, |_, _| ())
        .unwrap();
    let was = room.now(task);
    assert!(was.resolved.is_some());
    let next = |room: &Room| {
        let state = State::replay(&room.events());
        let mut all = state
            .tasks
            .into_values()
            .filter(|one| one.after == Some(task));
        let next = all.next().unwrap();
        assert!(all.next().is_none());
        next
    };
    let before = next(&room);
    let said = room
        .close(&closer(), json!({"id": task.to_string(), "reopen": true}))
        .ok()
        .unwrap();
    assert!(room.now(task).resolved.is_none());

    room.undo(said).unwrap();

    let is = room.on_disk(task);
    assert_eq!((is.status, is.resolved), (Status::Done, was.resolved));
    let after = next(&room);
    assert_eq!((&after.title, &after.date), (&before.title, &before.date));
    assert_eq!(texts(&after), [("Fill the can", false)]);
}
