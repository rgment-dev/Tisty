use tisty_core::api::mcp::agent::through_plugin;

use super::*;

const PAGE: &str = "My notes stay.\n\n- [ ] Buy paint\n- [x] Sand\n- [ ] Tape\n- [x] Clean\n\nAnd these words too.\n";

struct Paged {
    task: TaskId,
    steps: Vec<StepId>,
    file: String,
}

impl Room {
    fn paged(&self) -> Paged {
        let task = self.task("Paint the hall", None);
        let steps = self.steps(task, &["Buy paint", "Sand", "Tape", "Clean"]);
        self.tick(task, steps[1]);
        self.tick(task, steps[3]);
        let file = crate::answers::task_docs::making(
            &self.session,
            task.to_string(),
            Some(PAGE.to_owned()),
        )
        .unwrap()
        .file;
        assert_eq!(self.body(&file), PAGE);
        Paged { task, steps, file }
    }

    fn body(&self, file: &str) -> String {
        tisty_core::docs::read(&self.paths().docs(), file).unwrap()
    }
}

fn said_around(body: &str, lines: &[&str]) {
    let found: Vec<&str> = body
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let mut expected = vec!["My notes stay."];
    expected.extend(lines);
    expected.push("And these words too.");
    assert_eq!(found, expected, "{body}");
}

#[test]
fn the_page_of_a_task_says_the_steps_as_they_were_left() {
    let room = room();
    let page = room.paged();
    let step = |at: usize| page.steps[at].to_string();

    room.changed(
        page.task,
        json!({"steps": [
            {"text": "Open a window"},
            {"id": step(0), "text": "Buy white paint"},
            {"id": step(2), "done": true},
            {"id": step(3), "remove": true},
        ]}),
    );

    said_around(
        &room.body(&page.file),
        &[
            "- [ ] Buy white paint",
            "- [x] Sand",
            "- [x] Tape",
            "- [ ] Open a window",
        ],
    );
}

#[test]
fn the_page_rewords_unticks_and_loses_steps_that_were_ticked() {
    let room = room();
    let page = room.paged();
    let step = |at: usize| page.steps[at].to_string();

    room.changed(
        page.task,
        json!({"steps": [
            {"id": step(1), "text": "Sand it well"},
            {"id": step(3), "done": false},
        ]}),
    );
    said_around(
        &room.body(&page.file),
        &[
            "- [ ] Buy paint",
            "- [x] Sand it well",
            "- [ ] Tape",
            "- [ ] Clean",
        ],
    );

    room.changed(
        page.task,
        json!({"steps": [{"id": step(1), "remove": true}]}),
    );
    said_around(
        &room.body(&page.file),
        &["- [ ] Buy paint", "- [ ] Tape", "- [ ] Clean"],
    );
}

#[test]
fn a_page_the_person_locked_is_left_as_it_is() {
    let room = room();
    let page = room.paged();
    let doc = tisty_core::task_docs::of(&held(&room.session).state, page.task)
        .unwrap()
        .id;
    room.commit(Op::DocLock { id: doc });

    room.changed(
        page.task,
        json!({"steps": [{"id": page.steps[0].to_string(), "done": true}]}),
    );

    assert!(room.on_disk(page.task).steps[0].done);
    assert_eq!(room.body(&page.file), PAGE);
}

#[test]
fn a_task_with_no_page_gets_none_from_a_change_of_its_steps() {
    let room = room();
    let task = room.task("Paint the hall", None);

    room.changed(task, json!({"steps": [{"text": "Sand", "done": true}]}));

    assert!(tisty_core::task_docs::of(&held(&room.session).state, task).is_none());
    let files = std::fs::read_dir(room.paths().docs()).unwrap().count();
    assert_eq!(files, 0);
}

#[test]
fn what_a_plugin_writes_is_signed_by_the_persons_computer_in_its_name() {
    let room = room();
    room.seat_an_agent();
    let task = room.task("Paint the hall", None);
    let person = held(&room.session).config.device_id.clone();
    let before = room.written();
    let ids = |room: &Room| {
        room.events()
            .iter()
            .map(|one| serde_json::to_string(one).unwrap())
            .collect::<std::collections::BTreeSet<_>>()
    };
    let already = ids(&room);

    room.changed(task, json!({"title": "New", "steps": [{"text": "Sand"}]}));
    room.close(&closer(), json!({"id": task.to_string()}))
        .ok()
        .unwrap();

    let events = room.events();
    let new: Vec<&Event> = events
        .iter()
        .filter(|one| !already.contains(&serde_json::to_string(one).unwrap()))
        .collect();
    assert!(before < events.len());
    assert!(new.len() >= 3, "{new:?}");
    for one in new {
        assert_eq!(one.device, person, "{one:?}");
        assert_eq!(one.via, Some(through_plugin("kanban-board")), "{one:?}");
    }
}

#[test]
fn what_the_person_writes_after_a_plugin_is_not_in_its_name() {
    let room = room();
    let task = room.task("Paint the hall", None);
    room.changed(task, json!({"title": "New"}));

    room.commit(Op::TaskHide { id: task });

    let events = room.events();
    let hidden = events
        .iter()
        .find(|one| matches!(one.op, Op::TaskHide { .. }))
        .unwrap();
    assert_eq!(hidden.via, None);
}

#[test]
fn no_words_are_marked_while_the_permission_to_talk_with_an_agent_waits() {
    let room = room();
    let plain = room.task("Paint the hall", None);
    let held_back = room.task("Paint the stairs", None);
    let asked =
        |task: TaskId| json!({"id": task.to_string(), "title": "New", "steps": [{"text": "Sand"}]});
    assert!(!crate::plugins::kept::talked::converses(&talker()));

    room.change(&changer(), asked(plain)).ok().unwrap();
    room.change(&talker(), asked(held_back)).ok().unwrap();

    assert!(room.on_disk(plain).talked.is_empty());
    assert!(room.on_disk(held_back).talked.is_empty());
}

fn on_the_second_look<'a>(looks: &'a Cell<u32>, then: &'a dyn Fn()) -> impl Fn() -> bool + 'a {
    move || {
        looks.set(looks.get() + 1);
        if looks.get() == 2 {
            then();
        }
        false
    }
}

fn moved_by_another_computer(paths: &Paths, task: TaskId, list: ListId) {
    let mut beside = Store::open(paths.store(), DeviceId("dev_elsewhere".into())).unwrap();
    let d = TaskMove {
        list: Some(Some(list)),
        ..TaskMove::default()
    };
    beside.append(Op::TaskMove { id: task, d }).unwrap();
}

#[test]
fn a_task_another_program_moved_out_of_reach_is_missing_to_the_next_call() {
    let room = room();
    let home = room.list("Home");
    let work = room.list("Work");
    let task = room.task("Water the plants", Some(home));
    let id = task.to_string();
    let record = changer_of(home);
    assert!(
        room.change(&record, json!({"id": id, "title": "Water"}))
            .is_ok()
    );

    moved_by_another_computer(&room.paths(), task, work);

    let fault = room.change(&record, json!({"id": id, "title": "Again"}));
    assert_eq!(fault.err(), Some(missing()));
    assert_eq!(room.on_disk(task).title, "Water");
    let close = room.close(&closer_of(home), json!({"id": id}));
    assert_eq!(close.err(), Some(missing()));
    assert!(room.on_disk(task).is_open());
}

#[test]
fn a_task_moved_out_of_reach_while_its_change_is_on_the_way_is_not_changed() {
    let room = room();
    let home = room.list("Home");
    let work = room.list("Work");
    let task = room.task("Water the plants", Some(home));
    let record = changer_of(home);
    let paths = room.paths();
    let looks = Cell::new(0);
    let moved = || moved_by_another_computer(&paths, task, work);
    let stopped = on_the_second_look(&looks, &moved);

    let said = room
        .tending(&passing(&record), CHANGE, &stopped)
        .changed(&json!({"id": task.to_string(), "title": "Mine"}));

    assert_eq!(said.err(), Some(missing()));
    assert_eq!(room.on_disk(task).title, "Water the plants");
    assert_eq!(room.on_disk(task).list, Some(work));
}

#[test]
fn a_task_moved_out_of_reach_while_its_close_is_on_the_way_is_not_closed() {
    let room = room();
    let home = room.list("Home");
    let work = room.list("Work");
    let task = room.task("Water the plants", Some(home));
    let record = closer_of(home);
    let paths = room.paths();
    let looks = Cell::new(0);
    let moved = || moved_by_another_computer(&paths, task, work);
    let stopped = on_the_second_look(&looks, &moved);

    let said = room
        .tending(&passing(&record), CLOSE, &stopped)
        .closed(&json!({"id": task.to_string()}));

    assert_eq!(said.err(), Some(missing()));
    assert!(room.on_disk(task).is_open());
}

#[test]
fn a_tag_another_program_puts_on_while_a_change_is_on_the_way_stays() {
    let room = room();
    let task = room.task("Water the plants", None);
    let paths = room.paths();
    let looks = Cell::new(0);
    let tagged = || {
        let mut beside = Store::open(paths.store(), DeviceId("dev_elsewhere".into())).unwrap();
        let tags = Some(vec![tisty_core::model::Tag::written("urgent").unwrap()]);
        let d = TaskPatch {
            tags,
            ..TaskPatch::default()
        };
        beside.append(Op::TaskUpdate { id: task, d }).unwrap();
    };
    let stopped = on_the_second_look(&looks, &tagged);

    let said = room
        .tending(&passing(&changer()), CHANGE, &stopped)
        .changed(&json!({"id": task.to_string(), "addTags": ["home"]}));

    assert!(said.is_ok());
    let is = room.on_disk(task);
    let tags: Vec<&str> = is.tags.iter().map(|tag| tag.as_str()).collect();
    assert_eq!(tags, ["urgent", "home"]);
}

#[test]
fn a_reminder_taken_off_while_a_change_is_on_the_way_does_not_come_back_unasked() {
    let room = room();
    let task = room.task("Water the plants", None);
    room.changed(
        task,
        json!({"reminders": ["2031-04-01T08:00", "2031-04-02T08:00"]}),
    );
    let paths = room.paths();
    let looks = Cell::new(0);
    let taken = || {
        let mut beside = Store::open(paths.store(), DeviceId("dev_elsewhere".into())).unwrap();
        let d = TaskPatch {
            reminders: Some(Vec::new()),
            ..TaskPatch::default()
        };
        beside.append(Op::TaskUpdate { id: task, d }).unwrap();
    };
    let stopped = on_the_second_look(&looks, &taken);

    let args = json!({"id": task.to_string(), "reminders": ["2031-04-01T08:00"]});
    let said = room
        .tending(&passing(&quiet()), CHANGE, &stopped)
        .changed(&args);

    assert!(said.is_err());
    assert!(room.on_disk(task).reminders.is_empty());
}

#[test]
fn a_reminder_that_stays_keeps_the_zone_it_rings_in() {
    let room = room();
    let d = TaskAdd {
        reminders: vec![DateSpec::fixed(day("2031-04-01T08:00").at, "Asia/Tokyo")],
        ..TaskAdd::new("Call Tokyo".to_owned(), "a0")
    };
    let was = d.reminders.clone();
    let task = room.add(d);

    let args = json!({
        "id": task.to_string(), "title": "Call them", "reminders": ["2031-04-01T08:00"],
    });
    assert!(room.change(&quiet(), args).is_ok());

    assert_eq!(room.now(task).title, "Call them");
    assert_eq!(room.now(task).reminders, was);
}

#[test]
fn commit_unless_writes_only_when_the_judgment_says_it_is_not_settled() {
    let room = room();
    let task = room.task("Water the plants", None);
    let hide = || vec![Op::TaskHide { id: task }];
    let before = room.written();

    let settled = held(&room.session).commit_unless(hide(), |_| true).unwrap();

    assert!(!settled);
    assert_eq!(room.written(), before);
    assert!(!room.now(task).hidden);

    let open = held(&room.session)
        .commit_unless(hide(), |events| events.len() != before)
        .unwrap();

    assert!(open);
    assert_eq!(room.written(), before + 1);
    assert!(room.now(task).hidden);
    assert!(room.on_disk(task).hidden);
}

#[test]
fn a_call_that_was_stopped_is_cancelled_and_writes_nothing() {
    let room = room();
    let task = room.task("Water the plants", None);
    let before = room.written();
    let args = json!({"id": task.to_string(), "title": "New"});

    for at in [1, 2] {
        let looks = Cell::new(0);
        let stopped = || {
            looks.set(looks.get() + 1);
            looks.get() >= at
        };
        let changed = room
            .tending(&passing(&changer()), CHANGE, &stopped)
            .changed(&args);
        looks.set(0);
        let closed = room
            .tending(&passing(&closer()), CLOSE, &stopped)
            .closed(&json!({"id": task.to_string()}));

        assert_eq!(changed.err(), Some(Refused::Cancelled.into()), "{at}");
        assert_eq!(closed.err(), Some(Refused::Cancelled.into()), "{at}");
        assert_eq!(room.written(), before, "{at}");
    }
}

#[test]
fn a_call_waiting_for_its_turn_can_be_stopped() {
    let room = room();
    let task = room.task("Water the plants", None);
    for _ in 0..crate::plugins::kept::pace::MOST_CHANGED {
        assert!(
            held(&room.session)
                .tended
                .pace
                .turn("kanban-board")
                .is_none()
        );
    }
    let looks = Cell::new(0);
    let stopped = || {
        looks.set(looks.get() + 1);
        looks.get() > 2
    };
    let before = room.written();

    let said = room
        .tending(&passing(&changer()), CHANGE, &stopped)
        .changed(&json!({"id": task.to_string(), "title": "New"}));

    assert_eq!(said.err(), Some(Refused::Cancelled.into()));
    assert_eq!(looks.get(), 3);
    assert_eq!(room.written(), before);
}

#[test]
#[ignore = "it measures and judges no time: run it by name with its output shown"]
fn fifty_changes_in_a_row_on_a_thousand_tasks() {
    let room = room();
    let ids: Vec<TaskId> = (0..1000).map(|_| Ulid::generate()).collect();
    let ops = ids
        .iter()
        .map(|id| Op::TaskAdd {
            id: *id,
            d: TaskAdd::new("Water the plants", "a0"),
        })
        .collect();
    held(&room.session).commit_all(ops).unwrap();
    let mut each = Vec::new();
    let all = std::time::Instant::now();

    for id in ids.iter().take(50) {
        let one = std::time::Instant::now();
        let said = room.changed(*id, json!({"title": "Watered"}));
        each.push(one.elapsed());
        assert!(said.told.is_some());
    }

    let total = all.elapsed();
    each.sort();
    eprintln!(
        "50 changes on 1000 tasks: total {total:?}, median {:?}, slowest {:?}",
        each[25], each[49]
    );
}
