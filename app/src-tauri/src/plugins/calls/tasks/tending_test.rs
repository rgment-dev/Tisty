use std::cell::Cell;
use std::collections::BTreeMap;

use serde_json::{Value, json};
use tisty_core::event::{
    DeviceKind, Event, ListAdd, StepAdd, StepRef, TaskAdd, TaskMove, TaskPatch,
};
use tisty_core::model::{DateSpec, ListId, Priority, StepId, TaskId};
use tisty_core::store::read_all;
use tisty_core::{DeviceId, Op, Paths, State, Store, Task};
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::manifest::Reach;
use tisty_plugin::record::{Grant, Installed};
use tisty_plugin::trust::Provenance;
use ulid::Ulid;

use super::*;
use crate::held;
use crate::housed::Housed;
use crate::plugins::door::pass::testing::passing;

const CHANGE: &str = "tasks.change";
const CLOSE: &str = "tasks.close";

#[path = "tending_closing_test.rs"]
mod closing;
#[path = "tending_guarding_test.rs"]
mod guarding;
#[path = "tending_undoing_test.rs"]
mod undoing;
#[path = "tending_writing_test.rs"]
mod writing;

struct Room {
    session: Housed<Mutex<Session>>,
}

fn room() -> Room {
    let session = Housed::new(|at| {
        let paths = Paths::new(at.join("data"), at.join("config"));
        std::fs::create_dir_all(paths.docs()).unwrap();
        let mut session = Session::at(paths).unwrap();
        session.locale = Some("en-US".to_owned());
        Mutex::new(session)
    });
    Room { session }
}

fn agent() -> DeviceId {
    DeviceId("dev_agent".into())
}

fn joining() -> Op {
    Op::DeviceJoin {
        d: agent(),
        k: Some(DeviceKind::Agent),
        p: None,
    }
}

fn grant(permission: &str, reach: Reach) -> Grant {
    Grant {
        id: permission.to_owned(),
        required: true,
        reach,
        within: None,
    }
}

fn holding(permission: &str, reach: Reach) -> Installed {
    let granted = vec![grant(permission, reach)];
    Installed {
        id: "kanban-board".to_owned(),
        name: "Kanban".to_owned(),
        version: "1.0.0".to_owned(),
        api: "1.1.0".to_owned(),
        print: "abc".to_owned(),
        provenance: Provenance::Reviewed,
        sealed_by: None,
        declared: granted.clone(),
        granted,
        guides: BTreeMap::new(),
        linked: Vec::new(),
        stated: tisty_plugin::runs::Stated::default(),
    }
}

fn changer() -> Installed {
    let mut record = quiet();
    let shows = grant("notices.show", Reach::Everything);
    record.declared.push(shows.clone());
    record.granted.push(shows);
    record
}

/// One the person lets change tasks and show nothing.
fn quiet() -> Installed {
    holding(CHANGE, Reach::Everything)
}

fn changer_of(list: ListId) -> Installed {
    holding(CHANGE, Reach::List(list.to_string()))
}

fn closer() -> Installed {
    holding(CLOSE, Reach::Everything)
}

fn closer_of(list: ListId) -> Installed {
    holding(CLOSE, Reach::List(list.to_string()))
}

fn talker() -> Installed {
    let mut record = changer();
    record.provenance = Provenance::ReviewedToChangeTisty;
    let talks = grant("talks.open", Reach::Everything);
    record.declared.push(talks.clone());
    record.granted.push(talks);
    record
}

fn missing() -> Fault {
    Refused::Missing.into()
}

fn waits_for_the_person() -> Fault {
    Refused::For(Cause::Change).into()
}

fn day(said: &str) -> DateSpec {
    let day = serde_json::from_value(json!(said)).unwrap();
    crate::plugins::asking::tasks::spec(day)
}

impl Room {
    fn paths(&self) -> Paths {
        held(&self.session).paths.clone()
    }

    fn commit(&self, op: Op) {
        held(&self.session).commit(op).unwrap();
    }

    fn by_agent(&self, op: Op) {
        let root = self.paths().store();
        let joined = held(&self.session).state.agents.contains(&agent());
        let mut beside = Store::open(root, agent()).unwrap();
        if !joined {
            beside.append(joining()).unwrap();
        }
        beside.append(op).unwrap();
        drop(beside);
        held(&self.session).reload().unwrap();
    }

    fn seat_an_agent(&self) {
        let root = self.paths().store();
        Store::open(root, agent())
            .unwrap()
            .append(joining())
            .unwrap();
        let mut now = held(&self.session);
        now.reload().unwrap();
        now.config.agent_id = Some(agent());
        assert!(now.seated_agent().is_some());
    }

    fn list(&self, name: &str) -> ListId {
        let id = Ulid::generate();
        let d = ListAdd {
            name: name.into(),
            order: "a0".into(),
            color: None,
        };
        self.commit(Op::ListAdd { id, d });
        id
    }

    fn add(&self, d: TaskAdd) -> TaskId {
        let id = Ulid::generate();
        self.commit(Op::TaskAdd { id, d });
        id
    }

    fn task(&self, title: &str, list: Option<ListId>) -> TaskId {
        let mut d = TaskAdd::new(title, "a0");
        d.list = list;
        d.for_person = true;
        self.add(d)
    }

    fn steps(&self, task: TaskId, texts: &[&str]) -> Vec<StepId> {
        let mut order = tisty_core::order::first();
        texts
            .iter()
            .map(|text| {
                let step = Ulid::generate();
                let d = StepAdd {
                    step,
                    text: (*text).to_owned(),
                    order: order.clone(),
                };
                order = tisty_core::order::after(&order);
                self.commit(Op::StepAdd { id: task, d });
                step
            })
            .collect()
    }

    fn tick(&self, task: TaskId, step: StepId) {
        let d = StepRef { step };
        self.commit(Op::StepDone { id: task, d });
    }

    fn open_to_agents(&self, task: TaskId) {
        let d = TaskPatch {
            open_to_agents: Some(true),
            ..TaskPatch::default()
        };
        self.commit(Op::TaskUpdate { id: task, d });
    }

    fn now(&self, task: TaskId) -> Task {
        held(&self.session).state.tasks[&task].clone()
    }

    fn events(&self) -> Vec<Event> {
        read_all(self.paths().store()).unwrap()
    }

    fn written(&self) -> usize {
        self.events().len()
    }

    fn on_disk(&self, task: TaskId) -> Task {
        State::replay(&self.events()).tasks[&task].clone()
    }

    fn tending<'a>(
        &'a self,
        pass: &'a Pass,
        permission: &'a str,
        stopped: &'a dyn Fn() -> bool,
    ) -> Tending<'a> {
        Tending {
            session: &self.session,
            pass,
            permission,
            stopped,
        }
    }

    fn change(&self, record: &Installed, args: Value) -> Result<Tended, Fault> {
        self.tending(&passing(record), CHANGE, &|| false)
            .changed(&args)
    }

    fn close(&self, record: &Installed, args: Value) -> Result<Tended, Fault> {
        self.tending(&passing(record), CLOSE, &|| false)
            .closed(&args)
    }

    fn changed(&self, task: TaskId, mut args: Value) -> Tended {
        args["id"] = json!(task.to_string());
        self.change(&changer(), args).ok().unwrap()
    }

    fn refused_change(&self, record: &Installed, task: TaskId, mut args: Value) -> Fault {
        args["id"] = json!(task.to_string());
        let before = self.written();
        let fault = self.change(record, args).err().expect("it was let through");
        assert_eq!(self.written(), before, "a refused call wrote");
        fault
    }
}

fn texts(task: &Task) -> Vec<(&str, bool)> {
    task.steps
        .iter()
        .map(|step| (step.text.as_str(), step.done))
        .collect()
}

type Holds = fn(&Task);

#[test]
fn each_field_that_is_named_changes_and_every_other_one_stays() {
    let room = room();
    let list = room.list("Home");
    let task = room.task("Paint the hall", None);
    room.changed(
        task,
        json!({"day": "2031-03-01", "addTags": ["house"], "priority": "minor"}),
    );
    let calls: [(Value, Holds); 7] = [
        (json!({"title": "Paint the stairs"}), |is| {
            assert_eq!(is.title, "Paint the stairs");
        }),
        (json!({"day": "2031-04-02"}), |is| {
            assert_eq!(is.date, Some(day("2031-04-02")));
        }),
        (json!({"deadline": "2031-05-03"}), |is| {
            assert_eq!(is.deadline, Some(day("2031-05-03")));
        }),
        (json!({"priority": "do"}), |is| {
            assert_eq!(is.priority, Priority::Do);
        }),
        (
            json!({"reminders": ["2031-04-02T09:30", "2031-04-01T08:00", "2031-04-02T09:30"]}),
            |is| {
                assert_eq!(
                    is.reminders,
                    [day("2031-04-01T08:00"), day("2031-04-02T09:30")]
                );
            },
        ),
        (json!({"addTags": ["paint", "house"]}), |is| {
            let tags: Vec<&str> = is.tags.iter().map(|tag| tag.as_str()).collect();
            assert_eq!(tags, ["house", "paint"]);
        }),
        (json!({"removeTags": ["house"]}), |is| {
            let tags: Vec<&str> = is.tags.iter().map(|tag| tag.as_str()).collect();
            assert_eq!(tags, ["paint"]);
        }),
    ];
    for (args, holds) in calls {
        let was = room.now(task);
        let said = room.changed(task, args.clone());
        let is = room.now(task);
        holds(&is);
        assert_eq!(said.things, [task], "{args}");
        assert!(said.told.is_some(), "{args}");
        assert_eq!(room.on_disk(task), is, "{args}");
        let named = args.as_object().unwrap();
        let kept = |key: &str| !named.contains_key(key);
        assert!(!kept("title") || is.title == was.title, "{args}");
        assert!(!kept("day") || is.date == was.date, "{args}");
        assert!(!kept("deadline") || is.deadline == was.deadline, "{args}");
        assert!(!kept("priority") || is.priority == was.priority, "{args}");
        assert!(
            !kept("reminders") || is.reminders == was.reminders,
            "{args}"
        );
        assert!(
            !(kept("addTags") && kept("removeTags")) || is.tags == was.tags,
            "{args}"
        );
        assert_eq!(is.list, was.list, "{args}");
    }

    room.changed(task, json!({"list": list.to_string()}));

    assert_eq!(room.now(task).list, Some(list));
    assert_eq!(room.on_disk(task).list, Some(list));
}

#[test]
fn null_takes_off_the_day_the_deadline_the_priority_and_the_list() {
    let room = room();
    let list = room.list("Home");
    let task = room.task("Paint the hall", Some(list));
    room.changed(
        task,
        json!({"day": "2031-03-01", "deadline": "2031-03-09", "priority": "decide"}),
    );

    room.changed(
        task,
        json!({"day": null, "deadline": null, "priority": null, "list": null}),
    );

    let is = room.on_disk(task);
    assert_eq!(
        (is.date, is.deadline, is.priority, is.list),
        (None, None, Priority::Unset, None)
    );
    assert_eq!(is.title, "Paint the hall");
}

#[test]
fn a_reminder_with_no_hour_is_invalid() {
    let room = room();
    let task = room.task("Paint the hall", None);

    let fault = room.refused_change(
        &changer(),
        task,
        json!({"reminders": ["2031-04-01T08:00", "2031-04-02"]}),
    );

    assert_eq!(fault, Fault::invalid("reminders"));
}

#[test]
fn steps_are_added_reworded_ticked_unticked_and_taken_out() {
    let room = room();
    let task = room.task("Paint the hall", None);
    let steps = room.steps(task, &["Buy paint", "Sand", "Tape", "Clean"]);
    room.tick(task, steps[2]);

    room.changed(
        task,
        json!({"steps": [
            {"text": "Open a window"},
            {"text": "Cover the floor", "done": true},
            {"id": steps[0].to_string(), "text": "Buy white paint"},
            {"id": steps[1].to_string(), "done": true},
            {"id": steps[2].to_string(), "done": false},
            {"id": steps[3].to_string(), "remove": true},
        ]}),
    );

    let expected = [
        ("Buy white paint", false),
        ("Sand", true),
        ("Tape", false),
        ("Open a window", false),
        ("Cover the floor", true),
    ];
    assert_eq!(texts(&room.now(task)), expected);
    assert_eq!(texts(&room.on_disk(task)), expected);
    assert_eq!(room.now(task).title, "Paint the hall");
}

#[test]
fn what_already_stands_as_asked_writes_nothing_and_is_not_told() {
    let room = room();
    let list = room.list("Home");
    let task = room.task("Paint the hall", Some(list));
    let steps = room.steps(task, &["Buy paint", "Sand"]);
    room.tick(task, steps[1]);
    let asked = json!({
        "title": "Paint the hall", "day": "2031-03-01", "deadline": "2031-03-09T10:00",
        "priority": "delegate", "reminders": ["2031-03-01T08:00"], "addTags": ["house"],
        "removeTags": ["garden"], "list": list.to_string(),
        "steps": [
            {"id": steps[0].to_string(), "text": "Buy paint", "done": false},
            {"id": steps[1].to_string(), "done": true},
            {"id": steps[0].to_string().to_lowercase()},
        ],
    });
    let mut first = asked.clone();
    first["steps"] = json!([]);
    room.changed(task, first);
    let before = room.written();
    let mut again = asked;
    again["steps"].as_array_mut().unwrap().pop();

    let said = room.changed(task, again);

    assert!(said.told.is_none());
    assert_eq!(said.things, [task]);
    assert_eq!(room.written(), before);
}

#[test]
fn nothing_but_the_id_asks_for_nothing() {
    let room = room();
    let task = room.task("Paint the hall", None);
    let before = room.written();

    let said = room.changed(task, json!({}));

    assert!(said.told.is_none());
    assert_eq!(room.written(), before);
}

#[test]
fn a_reminder_that_was_not_there_needs_the_permission_to_show_notices() {
    let room = room();
    let task = room.task("Paint the wall", None);
    let id = task.to_string();
    let first = json!({"reminders": ["2031-04-01T08:00", "2031-04-02T08:00"]});
    room.changed(task, first);
    let was = room.now(task);

    let moved = json!({"title": "Mine", "reminders": ["2031-04-01T09:00"]});
    let fault = room.refused_change(&quiet(), task, moved);
    let lacks = crate::plugins::door::lacks::of(&quiet(), "notices.show");
    assert_eq!(fault, lacks);
    assert_eq!(room.now(task), was);

    for asked in [
        json!({"id": id, "title": "Paint the stairs"}),
        json!({"id": id, "reminders": ["2031-04-02T08:00"]}),
        json!({"id": id, "reminders": []}),
    ] {
        assert!(room.change(&quiet(), asked.clone()).is_ok(), "{asked}");
    }
    let is = room.now(task);
    assert_eq!(is.title, "Paint the stairs");
    assert!(is.reminders.is_empty());
}
