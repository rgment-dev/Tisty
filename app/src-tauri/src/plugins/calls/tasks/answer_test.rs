use std::collections::BTreeMap;
use std::time::Duration;

use serde_json::json;
use tisty_core::event::{DeviceKind, Event, ListAdd, TaskAdd};
use tisty_core::model::{DateSpec, ListId};
use tisty_core::{DeviceId, Op, Paths, Pen, State, Store, TaskId};
use tisty_plugin::bridge::METHODS;
use tisty_plugin::calls::items::MOST_AT_A_TIME;
use tisty_plugin::calls::tasks::{LONGEST_NOTE, LONGEST_STEP, LONGEST_TITLE, MOST_STEPS};
use tisty_plugin::manifest::Reach;
use tisty_plugin::record::{Grant, Installed};
use tisty_plugin::trust::Provenance;
use ulid::Ulid;

use super::*;
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugin_bridge::lacks;
use crate::plugins::asking::tasks::Planned;
use crate::plugins::door::pass::let_in;
use crate::plugins::door::pass::testing::passing;
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::kept::pace::MOST_CHANGED;
use crate::plugins::kept::pace::{A_WHILE, Pace};

#[cfg(tisty_flag = "plugin_api_next")]
#[path = "answer_here_test.rs"]
mod here;

fn agent() -> DeviceId {
    DeviceId("dev_agent".into())
}

fn person() -> DeviceId {
    DeviceId("dev_laptop".into())
}

fn put(state: &mut State, who: &DeviceId, op: Op) {
    state.apply(&Event::new(who.clone(), jiff::Timestamp::now(), op));
}

fn seated() -> State {
    let mut state = State::default();
    put(
        &mut state,
        &agent(),
        Op::DeviceJoin {
            d: agent(),
            k: Some(DeviceKind::Agent),
            p: None,
        },
    );
    state
}

fn list(state: &mut State, name: &str) -> ListId {
    let id = Ulid::generate();
    let d = ListAdd {
        name: name.into(),
        order: "a0".into(),
        color: None,
    };
    put(state, &person(), Op::ListAdd { id, d });
    id
}

fn task_by(
    state: &mut State,
    who: &DeviceId,
    title: &str,
    list: Option<ListId>,
    for_person: bool,
) -> TaskId {
    let id = Ulid::generate();
    let mut d = TaskAdd::new(title, "a0");
    d.list = list;
    d.for_person = for_person;
    put(state, who, Op::TaskAdd { id, d });
    id
}

fn holding(reach: Reach, within: Option<String>) -> Installed {
    let granted = vec![Grant {
        id: PERMISSION.to_owned(),
        required: true,
        reach,
        within,
    }];
    Installed {
        id: "kanban-board".to_owned(),
        name: "Kanban".to_owned(),
        version: "1.0.0".to_owned(),
        api: "1.0.0".to_owned(),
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

fn writer() -> Installed {
    holding(Reach::Everything, None)
}

fn newer(record: Installed) -> Installed {
    Installed {
        api: "1.1.0".to_owned(),
        ..record
    }
}

/// One for the next minor that may show notices too.
#[cfg(tisty_flag = "plugin_api_next")]
fn ringing(record: Installed) -> Installed {
    let mut record = newer(record);
    let shows = Grant {
        id: "notices.show".to_owned(),
        required: false,
        reach: Reach::Everything,
        within: None,
    };
    record.declared.push(shows.clone());
    record.granted.push(shows);
    record
}

fn only(list: ListId) -> Installed {
    holding(Reach::List(list.to_string()), None)
}

fn plan(
    state: &State,
    record: &Installed,
    method: Method,
    args: Value,
) -> Result<Planned, Refused> {
    planned(state, &passing(record), Some(&agent()), method, &args).map_err(|fault| fault.why)
}

fn refused(state: &State, record: &Installed, method: Method, args: Value) -> Option<Refused> {
    plan(state, record, method, args).err()
}

fn run(state: &mut State, method: Method, args: Value) -> Planned {
    let said = plan(state, &writer(), method, args).unwrap();
    for op in &said.ops {
        put(state, &agent(), op.clone());
    }
    said
}

fn made_for_the_agents(state: &mut State, args: Value) -> TaskId {
    let mut planned = plan(state, &writer(), Method::TasksCreate, args).unwrap();
    for op in &mut planned.ops {
        if let Op::TaskAdd { d, .. } = op {
            d.for_person = false;
        }
        put(state, &agent(), op.clone());
    }
    planned.named
}

fn day_of(spec: &DateSpec) -> String {
    spec.at.date().to_string()
}

#[test]
fn on_a_persons_task_a_note_is_allowed() {
    let mut state = seated();
    let mine = task_by(&mut state, &person(), "pay the rent", None, true);

    let said = plan(
        &state,
        &writer(),
        Method::TasksAddNote,
        json!({"task": mine.to_string(), "text": "the landlord moved the date"}),
    )
    .unwrap();

    let [Op::TaskLog { id, d }] = said.ops.as_slice() else {
        panic!("{:?}", said.ops);
    };
    assert_eq!(*id, mine);
    assert_eq!(said.named, d.entry);
    assert_ne!(said.named, mine);
}

#[test]
fn no_bridge_method_closes_or_deletes_a_task() {
    let names: Vec<&str> = METHODS
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| name.starts_with("tasks."))
        .collect();
    assert_eq!(
        names,
        [
            "tasks.list",
            "tasks.get",
            "tasks.create",
            "tasks.addNote",
            "tasks.search",
            "tasks.listLists",
            "tasks.listRecords",
            "tasks.listNotes"
        ]
    );

    let mut state = seated();
    let own = made_for_the_agents(&mut state, json!({"title": "water the plants"}));
    let id = own.to_string();
    let every_ask = [
        (Method::TasksCreate, json!({"title": "x", "steps": ["a"]})),
        (
            Method::TasksAddNote,
            json!({"task": id, "text": "done and dusted"}),
        ),
    ];
    for (method, args) in every_ask {
        let said = plan(&state, &writer(), method, args).unwrap();
        for op in &said.ops {
            assert!(
                !matches!(
                    op,
                    Op::TaskDone { .. }
                        | Op::TaskResolve { .. }
                        | Op::TaskDrop { .. }
                        | Op::TaskHide { .. }
                        | Op::TaskUnresolve { .. }
                ),
                "{method:?} planned {op:?}"
            );
        }
    }
}

#[test]
fn with_no_agent_seated_a_write_is_closed_but_to_one_made_for_the_next_minor() {
    let mut state = seated();
    let own = task_by(&mut state, &agent(), "water the plants", None, false);
    let id = own.to_string();
    let asks = [
        (Method::TasksCreate, json!({"title": "x"})),
        (Method::TasksAddNote, json!({"task": id, "text": "hello"})),
    ];

    for (method, args) in asks {
        let off = Some(Refused::AgentsOff.into());
        let said = planned(&state, &passing(&writer()), None, method, &args).err();
        assert_eq!(said, off, "{method:?}");
        let said = planned(&state, &passing(&newer(writer())), None, method, &args).err();
        let still = off.filter(|_| cfg!(not(tisty_flag = "plugin_api_next")));
        assert_eq!(said, still, "{method:?}");
    }
}

#[test]
fn a_task_outside_the_granted_list_is_denied_for_every_write() {
    let mut state = seated();
    let home = list(&mut state, "Home");
    let work = list(&mut state, "Work");
    let outside = task_by(&mut state, &agent(), "file the report", Some(work), false);
    let loose = task_by(&mut state, &agent(), "loose end", None, false);
    let record = only(home);

    for id in [outside, loose] {
        let id = id.to_string();
        let note = json!({"task": id, "text": "hello"});
        assert_eq!(
            refused(&state, &record, Method::TasksAddNote, note),
            Some(Refused::Missing),
            "{id}"
        );
    }
}

#[test]
fn creating_in_a_list_outside_reach_is_denied_and_with_no_list_where_none_is_reached_is_invalid() {
    let mut state = seated();
    let home = list(&mut state, "Home");
    let work = list(&mut state, "Work");
    let record = only(home);

    assert_eq!(
        refused(
            &state,
            &record,
            Method::TasksCreate,
            json!({"title": "x", "list": work.to_string()})
        ),
        Some(Refused::Missing)
    );
    assert_eq!(
        refused(&state, &record, Method::TasksCreate, json!({"title": "x"})),
        Some(Refused::Invalid)
    );
    let in_reach = plan(
        &state,
        &record,
        Method::TasksCreate,
        json!({"title": "x", "list": home.to_string()}),
    )
    .unwrap();
    assert!(matches!(
        &in_reach.ops[0],
        Op::TaskAdd { d, .. } if d.list == Some(home)
    ));
}

#[test]
fn the_list_the_person_chose_narrows_a_wider_reach() {
    let mut state = seated();
    let home = list(&mut state, "Home");
    let work = list(&mut state, "Work");
    let at_home = task_by(&mut state, &agent(), "water", Some(home), false);
    let at_work = task_by(&mut state, &agent(), "report", Some(work), false);
    let record = holding(Reach::Everything, Some(home.to_string()));

    let note = |task: TaskId| json!({"task": task.to_string(), "text": "hello"});

    assert!(plan(&state, &record, Method::TasksAddNote, note(at_home)).is_ok());
    assert_eq!(
        refused(&state, &record, Method::TasksAddNote, note(at_work)),
        Some(Refused::Missing)
    );
}

#[test]
fn an_archived_list_and_an_unknown_one_are_denied_and_what_is_no_id_is_invalid() {
    let mut state = seated();
    let old = list(&mut state, "Old");
    put(&mut state, &person(), Op::ListArchive { id: old });

    assert_eq!(
        refused(
            &state,
            &writer(),
            Method::TasksCreate,
            json!({"title": "x", "list": old.to_string()})
        ),
        Some(Refused::Missing)
    );
    for (said, why) in [
        (Ulid::generate().to_string(), Refused::Missing),
        ("not a list".to_owned(), Refused::Invalid),
    ] {
        assert_eq!(
            refused(
                &state,
                &writer(),
                Method::TasksCreate,
                json!({"title": "x", "list": said})
            ),
            Some(why)
        );
    }
}

#[test]
fn a_closed_task_is_locked_and_a_hidden_dropped_or_unknown_one_is_missing() {
    let mut state = seated();
    let done = task_by(&mut state, &agent(), "done", None, false);
    let hidden = task_by(&mut state, &agent(), "hidden", None, false);
    let dropped = task_by(&mut state, &agent(), "dropped", None, false);
    put(
        &mut state,
        &person(),
        Op::TaskDone {
            id: done,
            filled: false,
        },
    );
    put(&mut state, &person(), Op::TaskHide { id: hidden });
    put(&mut state, &person(), Op::TaskDrop { id: dropped });

    for (id, why) in [
        (done, Refused::Locked),
        (hidden, Refused::Missing),
        (dropped, Refused::Missing),
        (Ulid::generate(), Refused::Missing),
    ] {
        let args = json!({"task": id.to_string(), "text": "hello"});
        assert_eq!(
            refused(&state, &writer(), Method::TasksAddNote, args),
            Some(why),
            "{id}"
        );
    }
}

#[test]
fn a_task_the_plugin_creates_is_the_persons_and_takes_its_notes() {
    let mut state = seated();
    let home = list(&mut state, "Home");
    let made = run(
        &mut state,
        Method::TasksCreate,
        json!({"title": "plan the trip", "list": home.to_string(), "steps": ["book"], "day": "2026-12-24"}),
    );
    let id = made.named;
    let task = &state.tasks[&id];
    assert!(!state.agents_own(task));
    assert_eq!((task.list, task.steps.len()), (Some(home), 1));

    let note = json!({"task": id.to_string(), "text": "tickets are on sale"});
    run(&mut state, Method::TasksAddNote, note);
    assert_eq!(
        state.tasks[&id].log.last().unwrap().body,
        "tickets are on sale"
    );
}

#[test]
fn on_a_task_the_agents_own_the_whole_contract_works() {
    let mut state = seated();
    let home = list(&mut state, "Home");
    let id = made_for_the_agents(
        &mut state,
        json!({"title": "  plan the trip  ", "list": home.to_string(), "steps": ["book", "pack"]}),
    );
    let key = id.to_string();
    let task = &state.tasks[&id];
    assert_eq!(task.title, "plan the trip");
    assert_eq!(task.list, Some(home));
    assert_eq!(task.created_by.as_ref(), Some(&agent()));
    let texts: Vec<&str> = task.steps.iter().map(|one| one.text.as_str()).collect();
    assert_eq!(texts, ["book", "pack"]);
    assert!(task.steps[0].order < task.steps[1].order);

    run(
        &mut state,
        Method::TasksAddNote,
        json!({"task": key, "text": "tickets bought"}),
    );
    assert_eq!(state.tasks[&id].log.last().unwrap().body, "tickets bought");
}

#[test]
fn bad_input_to_create_is_invalid() {
    let state = seated();
    let too_long = "x".repeat(LONGEST_TITLE + 1);
    let long_step = "x".repeat(LONGEST_STEP + 1);
    let many_steps = vec!["a"; MOST_STEPS + 1];

    for args in [
        json!({}),
        json!({"title": ""}),
        json!({"title": "   "}),
        json!({"title": 7}),
        json!({"title": too_long}),
        json!({"title": "x", "steps": "one"}),
        json!({"title": "x", "steps": [""]}),
        json!({"title": "x", "steps": [3]}),
        json!({"title": "x", "steps": [long_step]}),
        json!({"title": "x", "steps": many_steps}),
        json!({"title": "x", "list": 5}),
    ] {
        assert_eq!(
            refused(&state, &writer(), Method::TasksCreate, args.clone()),
            Some(Refused::Invalid),
            "{args}"
        );
    }
    let at_the_edge = json!({
        "title": "x".repeat(LONGEST_TITLE),
        "steps": vec!["a"; MOST_STEPS],
    });
    assert!(plan(&state, &writer(), Method::TasksCreate, at_the_edge).is_ok());
}

#[test]
fn bad_input_to_a_note_is_invalid() {
    let mut state = seated();
    let id = made_for_the_agents(&mut state, json!({"title": "water"}));
    let known = id.to_string();
    let too_long = "x".repeat(LONGEST_NOTE + 1);

    let asks = [
        (Method::TasksAddNote, json!({"task": known})),
        (Method::TasksAddNote, json!({"task": known, "text": "  "})),
        (
            Method::TasksAddNote,
            json!({"task": known, "text": too_long}),
        ),
        (Method::TasksAddNote, json!({"text": "hello"})),
    ];
    for (method, args) in asks {
        assert_eq!(
            refused(&state, &writer(), method, args.clone()),
            Some(Refused::Invalid),
            "{method:?} {args}"
        );
    }
    let at_the_edge = json!({"task": known, "text": "x".repeat(LONGEST_NOTE)});
    assert!(plan(&state, &writer(), Method::TasksAddNote, at_the_edge).is_ok());
}

#[test]
fn a_method_that_is_not_a_write_is_unknown_here() {
    let state = seated();

    assert_eq!(
        refused(&state, &writer(), Method::TasksList, json!({})),
        Some(Refused::Unknown)
    );
}

fn stored() -> (tempfile::TempDir, Paths) {
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::new(tmp.path().join("data"), tmp.path().join("config"));
    (tmp, paths)
}

fn seeded(paths: &Paths) -> (ListId, TaskId) {
    let mut agents = Store::open(paths.store(), agent()).unwrap();
    agents
        .append(Op::DeviceJoin {
            d: agent(),
            k: Some(DeviceKind::Agent),
            p: None,
        })
        .unwrap();
    let mut mine = Store::open(paths.store(), person()).unwrap();
    let home = Ulid::generate();
    let d = ListAdd {
        name: "Home".into(),
        order: "a0".into(),
        color: None,
    };
    mine.append(Op::ListAdd { id: home, d }).unwrap();
    let task = Ulid::generate();
    let mut d = TaskAdd::new("pay the rent", "a0");
    d.list = Some(home);
    d.for_person = true;
    mine.append(Op::TaskAdd { id: task, d }).unwrap();
    (home, task)
}

fn replayed(paths: &Paths) -> (State, Vec<Event>) {
    let events = tisty_core::store::read_all(paths.store()).unwrap();
    (State::replay(&events), events)
}

#[test]
fn a_note_written_through_the_store_carries_the_plugin_and_the_agent_device() {
    let (_tmp, paths) = stored();
    let (_home, task) = seeded(&paths);
    let (state, _) = replayed(&paths);
    let record = writer();
    let args = json!({"task": task.to_string(), "text": "the landlord moved the date"});

    let said = planned(
        &state,
        &passing(&record),
        Some(&agent()),
        Method::TasksAddNote,
        &args,
    )
    .unwrap();
    let done = written(&paths, &agent(), &passing(&record), said).unwrap();
    assert_eq!(done.told, Some(task));
    let reply = done.said;

    let (state, events) = replayed(&paths);
    let logged: Vec<&Event> = events
        .iter()
        .filter(|one| matches!(one.op, Op::TaskLog { .. }))
        .collect();
    assert_eq!(logged.len(), 1);
    assert_eq!(logged[0].device, agent());
    assert_eq!(logged[0].via.as_deref(), Some("plugin:kanban-board"));
    let entry = state.tasks[&task].log.last().unwrap();
    assert_eq!(entry.body, "the landlord moved the date");
    assert_eq!(entry.by.as_ref(), Some(&agent()));
    assert_eq!(reply, json!({"id": entry.id.to_string()}));
}

#[test]
fn a_note_on_a_task_that_went_while_it_was_planned_is_refused_instead_of_lost() {
    let (_tmp, paths) = stored();
    let (_home, id) = seeded(&paths);
    let (state, before) = replayed(&paths);
    let args = json!({"task": id.to_string(), "text": "the landlord moved the date"});
    let record = writer();
    let said = planned(
        &state,
        &passing(&record),
        Some(&agent()),
        Method::TasksAddNote,
        &args,
    )
    .unwrap();

    let person = DeviceId("dev_person".into());
    let mut store = Store::open(paths.store(), person).unwrap();
    store.append(Op::TaskDelete { id }).unwrap();

    let refused = written(&paths, &agent(), &passing(&record), said)
        .err()
        .unwrap();
    assert_eq!(refused.why, Refused::Missing);
    assert_eq!(replayed(&paths).1.len(), before.len() + 1);
}

#[test]
fn a_task_created_through_the_store_replays_with_its_steps_in_the_list() {
    let (_tmp, paths) = stored();
    let (home, _task) = seeded(&paths);
    let (state, _) = replayed(&paths);
    let record = only(home);
    let args =
        json!({"title": "plan the trip", "list": home.to_string(), "steps": ["book", "pack"]});

    let said = planned(
        &state,
        &passing(&record),
        Some(&agent()),
        Method::TasksCreate,
        &args,
    )
    .unwrap();
    let reply = written(&paths, &agent(), &passing(&record), said)
        .unwrap()
        .said;

    let id: TaskId = reply["id"].as_str().unwrap().parse().unwrap();
    let (state, events) = replayed(&paths);
    let task = &state.tasks[&id];
    assert_eq!(task.title, "plan the trip");
    assert_eq!(task.list, Some(home));
    assert_eq!(task.created_by.as_ref(), Some(&agent()));
    let texts: Vec<&str> = task.steps.iter().map(|one| one.text.as_str()).collect();
    assert_eq!(texts, ["book", "pack"]);
    assert!(
        !state.agents_own(task),
        "the signature takes it from nobody"
    );
    let ours: Vec<&Event> = events
        .iter()
        .filter(|one| one.device == agent() && one.entity_id() == Some(id))
        .collect();
    assert_eq!(ours.len(), 3);
    assert!(
        ours.iter()
            .all(|one| one.via.as_deref() == Some("plugin:kanban-board"))
    );
}

#[test]
fn a_task_already_said_done_still_takes_a_note() {
    let mut state = seated();
    let task = made_for_the_agents(&mut state, json!({"title": "ship it"}));
    put(
        &mut state,
        &agent(),
        Op::TaskResolve {
            id: task,
            d: tisty_core::event::Resolve::new(Ulid::generate()).as_word(true),
        },
    );
    assert!(state.tasks[&task].resolved.is_some());
    let note = json!({"task": task.to_string(), "text": "seen"});

    assert_eq!(refused(&state, &writer(), Method::TasksAddNote, note), None);
}

#[test]
fn control_characters_are_invalid_everywhere_and_a_new_line_or_tab_is_not() {
    let mut state = seated();
    let task = made_for_the_agents(&mut state, json!({"title": "plain"}));
    let id = task.to_string();

    for said in ["a\u{1b}[2Jb", "a\u{0}b", "a\rb", "a\u{9b}b"] {
        for (method, args) in [
            (Method::TasksCreate, json!({"title": said})),
            (Method::TasksCreate, json!({"title": "x", "steps": [said]})),
            (Method::TasksAddNote, json!({"task": id, "text": said})),
        ] {
            assert_eq!(
                refused(&state, &writer(), method, args.clone()),
                Some(Refused::Invalid),
                "{args}"
            );
        }
    }
    let body = json!({"task": id, "text": "one\n\ttwo"});
    assert_eq!(refused(&state, &writer(), Method::TasksAddNote, body), None);
}

#[test]
fn tasks_create_takes_a_day_a_deadline_and_an_hour() {
    let mut state = seated();

    let dated = made_for_the_agents(
        &mut state,
        json!({"title": "a", "day": "2026-12-24", "deadline": "2026-12-31"}),
    );
    let hours = made_for_the_agents(
        &mut state,
        json!({"title": "b", "day": "2026-12-24T09:30", "deadline": "2026-12-31T18:00"}),
    );
    let bare = made_for_the_agents(&mut state, json!({"title": "c"}));

    let task = &state.tasks[&dated];
    assert!(!task.date.as_ref().unwrap().has_time);
    assert_eq!(
        task.date.as_ref().map(day_of).as_deref(),
        Some("2026-12-24")
    );
    assert_eq!(
        task.deadline.as_ref().map(day_of).as_deref(),
        Some("2026-12-31")
    );
    let task = &state.tasks[&hours];
    let (day, deadline) = (task.date.as_ref().unwrap(), task.deadline.as_ref().unwrap());
    assert!(day.has_time && day.floating);
    assert_eq!(day.at.to_string(), "2026-12-24T09:30:00");
    assert_eq!(deadline.at.to_string(), "2026-12-31T18:00:00");
    assert!(state.tasks[&bare].date.is_none());
}

#[test]
fn tasks_create_with_a_bad_day_is_invalid() {
    let state = seated();

    for bad in [
        json!("tomorrow"),
        json!("2026-13-01"),
        json!("2026-12-24T25:00"),
        json!("2026-12-24T09:30:00"),
        json!("2026-12-24 09:30"),
        json!("2026-12-24T"),
        json!(20261224),
        json!(true),
    ] {
        for key in ["day", "deadline"] {
            let args = json!({"title": "x", key: bad});
            assert_eq!(
                refused(&state, &writer(), Method::TasksCreate, args),
                Some(Refused::Invalid),
                "{key} {bad}"
            );
        }
    }
}

fn fault_of(state: &State, record: &Installed, method: Method, args: Value) -> Fault {
    planned(state, &passing(record), Some(&agent()), method, &args).unwrap_err()
}

#[test]
fn an_optional_argument_said_as_null_is_refused_by_name() {
    let state = seated();

    for field in ["list", "steps", "day", "deadline"] {
        let mut args = json!({"title": "x"});
        args[field] = Value::Null;
        assert_eq!(
            fault_of(&state, &writer(), Method::TasksCreate, args),
            Fault::invalid(field)
        );
    }
}

#[test]
fn every_write_names_the_argument_of_the_wrong_type() {
    let mut state = seated();
    let id = made_for_the_agents(&mut state, json!({"title": "t"})).to_string();
    let writes: [(Method, Value, &[&str]); 2] = [
        (
            Method::TasksCreate,
            json!({"title": "x"}),
            &["title", "list", "steps", "day", "deadline"],
        ),
        (
            Method::TasksAddNote,
            json!({"task": id, "text": "a"}),
            &["task", "text"],
        ),
    ];

    for (method, good, fields) in writes {
        for field in fields {
            for bad in [json!(7), json!(true), json!({}), json!([7])] {
                let mut args = good.clone();
                args[*field] = bad;
                assert_eq!(
                    fault_of(&state, &writer(), method, args.clone()),
                    Fault::invalid(field),
                    "{method:?} {args}"
                );
            }
        }
    }
}

#[test]
fn no_write_takes_an_argument_it_does_not_know() {
    let mut state = seated();
    let id = made_for_the_agents(&mut state, json!({"title": "t"})).to_string();

    for (method, args) in [
        (Method::TasksCreate, json!({"title": "x", "body": "y"})),
        (
            Method::TasksAddNote,
            json!({"task": id, "text": "a", "body": "y"}),
        ),
    ] {
        assert_eq!(
            fault_of(&state, &writer(), method, args),
            Fault::invalid("body"),
            "{method:?}"
        );
    }
}

#[test]
fn a_list_that_does_not_exist_and_one_out_of_reach_are_missing_alike() {
    let mut state = seated();
    let home = list(&mut state, "Home");
    let work = list(&mut state, "Work");
    let record = only(home);
    let nowhere = Ulid::generate().to_string();

    for said in [nowhere, work.to_string()] {
        let args = json!({"title": "x", "list": said});
        assert_eq!(
            fault_of(&state, &record, Method::TasksCreate, args),
            Fault::from(Refused::Missing)
        );
    }
}

fn declared_examples(method: &str) -> Vec<(Value, Value)> {
    let document: Value = serde_json::from_str(include_str!(
        "../../../../../../packages/tisty-api/contract/openrpc.json"
    ))
    .unwrap();
    let declared = document["methods"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["name"] == method)
        .unwrap();
    declared["examples"]
        .as_array()
        .unwrap()
        .iter()
        .map(|example| {
            let args = example["params"]
                .as_array()
                .unwrap()
                .iter()
                .map(|one| {
                    (
                        one["name"].as_str().unwrap().to_owned(),
                        one["value"].clone(),
                    )
                })
                .collect::<serde_json::Map<_, _>>();
            (Value::Object(args), example["result"]["value"].clone())
        })
        .collect()
}

#[test]
fn every_declared_example_of_a_task_write_is_planned() {
    let mut state = seated();
    let home: ListId = "01JH2ZB7E5T8QH3MWK6XVN4D0R".parse().unwrap();
    let d = ListAdd {
        name: "Home".into(),
        order: "a0".into(),
        color: None,
    };
    put(&mut state, &person(), Op::ListAdd { id: home, d });
    let task: TaskId = "01JH2Z8Q4W3N7RV5KX0M9TCDEF".parse().unwrap();
    let d = TaskAdd::new("Vaccinate Rina", "a0");
    put(&mut state, &agent(), Op::TaskAdd { id: task, d });

    for (name, method) in [
        ("tasks.create", Method::TasksCreate),
        ("tasks.addNote", Method::TasksAddNote),
    ] {
        let examples = declared_examples(name);
        assert!(!examples.is_empty(), "{name}");
        for (args, value) in examples {
            let said = plan(&state, &writer(), method, args.clone()).unwrap();
            assert!(!said.ops.is_empty(), "{name} {args}");
            assert!(value["id"].is_string(), "{name}");
        }
    }
}

fn opened() -> (tempfile::TempDir, Mutex<Session>) {
    let (tmp, paths) = stored();
    seeded(&paths);
    let session = Mutex::new(Session::at(paths).unwrap());
    {
        let mut now = held(&session);
        now.config.agent_id = Some(agent());
        now.reload().ok().unwrap();
        assert!(now.seated_agent().is_some());
    }
    (tmp, session)
}

fn asked_of(
    session: &Mutex<Session>,
    record: &Installed,
    method: Method,
    args: Value,
) -> Result<Value, Refused> {
    let pass = let_in(record.clone(), method)?;
    call(session, &pass, method, &args, &|| false)
        .map(|written| written.said)
        .map_err(|fault| fault.why)
}

fn events(session: &Mutex<Session>) -> usize {
    let paths = held(session).paths.clone();
    tisty_core::store::read_all(paths.store()).unwrap().len()
}

#[test]
fn what_one_that_ever_talked_writes_in_a_task_is_marked() {
    let (_tmp, session) = opened();
    let mut record = writer();
    record.id = "writer-that-talked".to_owned();
    let private = held(&session).paths.private();
    let made = asked_of(
        &session,
        &record,
        Method::TasksCreate,
        json!({"title": "water"}),
    );
    let id = made.unwrap()["id"].as_str().unwrap().to_owned();
    let marks = |session: &Mutex<Session>| {
        let mut now = held(session);
        now.reload().ok().unwrap();
        now.state.tasks[&id.parse().unwrap()].talked.len()
    };
    assert_eq!(marks(&session), 0);

    crate::plugins::kept::talked::keep(&private, &record.id).unwrap();
    let note = json!({"task": id, "text": "noted"});
    asked_of(&session, &record, Method::TasksAddNote, note).unwrap();

    assert_eq!(marks(&session), 1);
}

#[test]
fn a_community_plugin_writes_twenty_times_in_ten_seconds_whatever_the_method_and_is_then_busy() {
    let (_tmp, session) = opened();
    let record = writer();
    let create = || json!({"title": "water"});
    let made = asked_of(&session, &record, Method::TasksCreate, create()).unwrap();
    let id = made["id"].as_str().unwrap();
    for turn in 1..MOST_AT_A_TIME {
        let (method, args) = match turn % 2 {
            0 => (Method::TasksCreate, create()),
            _ => (Method::TasksAddNote, json!({"task": id, "text": "noted"})),
        };
        asked_of(&session, &record, method, args).unwrap();
    }
    let written = events(&session);

    for (method, args) in [
        (Method::TasksCreate, create()),
        (
            Method::TasksAddNote,
            json!({"task": id, "text": "once more"}),
        ),
    ] {
        let said = asked_of(&session, &record, method, args);
        assert_eq!(said, Err(Refused::Busy), "{method:?}");
    }
    assert_eq!(events(&session), written);

    let mut other = writer();
    other.id = "other-board".to_owned();
    asked_of(&session, &other, Method::TasksCreate, create()).unwrap();
}

#[test]
fn one_of_tistys_own_keeps_the_same_pace_as_any_other() {
    let (_tmp, session) = opened();
    let mut record = writer();
    record.id = "ideas".to_owned();
    record.provenance = Provenance::ReviewedToChangeTisty;
    assert!(record.is_official());

    let create = || {
        asked_of(
            &session,
            &record,
            Method::TasksCreate,
            json!({"title": "x"}),
        )
    };
    for turn in 0..MOST_AT_A_TIME {
        let said = create();
        assert!(said.is_ok(), "{turn}: {said:?}");
    }
    assert_eq!(create(), Err(Refused::Busy));
}

#[test]
fn a_closed_task_is_missing_out_of_reach_and_locked_only_to_who_reaches_it() {
    let mut state = seated();
    let home = list(&mut state, "Home");
    let work = list(&mut state, "Work");
    let done = task_by(&mut state, &agent(), "report", Some(work), false);
    let put_done = Op::TaskDone {
        id: done,
        filled: false,
    };
    put(&mut state, &person(), put_done);
    let note = json!({"task": done.to_string(), "text": "hello"});

    for (record, why) in [
        (only(home), Refused::Missing),
        (only(work), Refused::Locked),
    ] {
        assert_eq!(
            refused(&state, &record, Method::TasksAddNote, note.clone()),
            Some(why)
        );
    }
}

#[test]
fn a_plugin_may_write_again_once_the_while_is_past() {
    let mut pace = Pace::default();
    let record = writer();
    let now = Instant::now();
    for _ in 0..MOST_AT_A_TIME {
        pace.asked(&record.id, now).unwrap();
    }

    let soon = pace.asked(&record.id, now + A_WHILE - Duration::from_millis(1));
    let later = pace.asked(&record.id, now + A_WHILE);

    assert_eq!(soon, Err(Refused::Busy));
    assert_eq!(later, Ok(()));
}

#[test]
fn a_store_someone_else_holds_refuses_as_busy_and_takes_the_same_write_later() {
    let (_tmp, paths) = stored();
    let (_home, task) = seeded(&paths);
    let (state, _) = replayed(&paths);
    let record = writer();
    let args = json!({"task": task.to_string(), "text": "the landlord moved the date"});
    let write = || {
        let said = planned(
            &state,
            &passing(&record),
            Some(&agent()),
            Method::TasksAddNote,
            &args,
        )
        .unwrap();
        written(&paths, &agent(), &passing(&record), said)
    };
    let theirs = std::fs::OpenOptions::new()
        .write(true)
        .open(paths.store().join(&agent().0).join(".lock"))
        .unwrap();
    theirs.lock().unwrap();
    assert_eq!(write().err().unwrap().why, Refused::Busy);

    theirs.unlock().unwrap();
    write().unwrap();
    assert_eq!(replayed(&paths).0.tasks[&task].log.len(), 1);
}

#[test]
fn a_write_tried_again_while_the_store_is_busy_spends_one_turn_of_the_pace() {
    let (_tmp, session) = opened();
    let record = writer();
    let create = || {
        asked_of(
            &session,
            &record,
            Method::TasksCreate,
            json!({"title": "water"}),
        )
    };
    create().unwrap();
    let store = held(&session).paths.store();
    let theirs = std::fs::OpenOptions::new()
        .write(true)
        .open(store.join(&agent().0).join(".lock"))
        .unwrap();
    theirs.lock().unwrap();
    let turns = || held(&session).paced.0[&record.id].len();
    for _ in 0..3 {
        assert_eq!(create(), Err(Refused::Busy));
        assert_eq!(turns(), 1);
    }
    theirs.unlock().unwrap();

    create().unwrap();
    assert_eq!(turns(), 2);
}

#[test]
fn more_writes_than_the_pace_lets_in_all_land_in_the_order_they_were_sent() {
    use crate::plugin_bridge::{Calls, patience, until_free};
    let (_tmp, session) = opened();
    let (calls, record, method) = (Calls::default(), writer(), Method::TasksCreate);
    let titles: Vec<String> = (0..MOST_AT_A_TIME + 3)
        .map(|n| format!("line {n}"))
        .collect();

    let work = async {
        for title in &titles {
            let args = json!({ "title": title });
            let make =
                |_| std::future::ready(call(&session, &passing(&record), method, &args, &|| false));
            let said = until_free(&calls, (&record.id, title), patience(method), make).await;
            assert!(said.is_ok(), "{title}: {:?}", said.err());
        }
    };
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap()
        .block_on(work);

    let store = held(&session).paths.store();
    let made: Vec<String> = tisty_core::store::read_all(store)
        .unwrap()
        .into_iter()
        .filter_map(|one| match one.op {
            Op::TaskAdd { d, .. } if d.title.starts_with("line ") => Some(d.title),
            _ => None,
        })
        .collect();
    assert_eq!(made, titles);
}

const PULL: &str = "https://github.com/ana/calendar/pull/7";

fn from_page(source: &str, list: Option<ListId>) -> Value {
    let mut args = json!({ "title": "Review the change", "source": source });
    if let Some(list) = list {
        args["list"] = json!(list.to_string());
    }
    args
}

fn answer(session: &Mutex<Session>, record: &Installed, source: &str) -> Written {
    let args = from_page(source, None);
    call(
        session,
        &passing(record),
        Method::TasksCreate,
        &args,
        &|| false,
    )
    .unwrap()
}

fn by_person(session: &Mutex<Session>, op: Op) {
    let root = held(session).paths.store().to_owned();
    Store::open(root, person()).unwrap().write_one(op).unwrap();
}

#[test]
fn a_page_makes_one_task_however_it_is_written_and_the_second_call_gives_it_back() {
    let (_kept, session) = opened();
    let first = answer(&session, &writer(), PULL);
    let id = first.told.unwrap();
    assert_eq!(first.said, json!({ "id": id.to_string(), "created": true }));

    let written = events(&session);
    for same in [
        PULL,
        "https://www.github.com/ana/calendar/pull/7/?utm_source=mail#discussion",
        "https://api.github.com/repos/ana/calendar/pulls/7",
        "HTTPS://github.com/ana/calendar/issues/7",
    ] {
        let again = answer(&session, &writer(), same);
        assert_eq!(
            again.said,
            json!({ "id": id.to_string(), "created": false }),
            "{same}"
        );
        assert!(again.told.is_none(), "{same}");
    }
    assert_eq!(events(&session), written);

    by_person(&session, Op::TaskDone { id, filled: false });
    let done = answer(&session, &writer(), PULL);
    assert_eq!(done.said, json!({ "id": id.to_string(), "created": false }));
}

#[test]
fn what_follows_an_address_tells_two_pages_apart_and_tracking_does_not() {
    let (_kept, session) = opened();
    let mut made = std::collections::BTreeSet::new();
    for page in [
        "https://news.ycombinator.com/item?id=1",
        "https://news.ycombinator.com/item?id=2",
        "https://app.example.com/#/a",
        "https://app.example.com/#/b",
        "https://docs.google.com/spreadsheets/d/1aB/edit#gid=1",
        "https://docs.google.com/spreadsheets/d/1aB/edit#gid=2",
    ] {
        made.insert(answer(&session, &writer(), page).told.unwrap());
    }
    assert_eq!(made.len(), 6);
    for same in [
        "https://news.ycombinator.com/item?id=1&utm_source=mail",
        "https://news.ycombinator.com/item?id=1&mc_eid=9fA2kLm83Q#comments",
        "https://news.ycombinator.com/item?id=1#:~:text=a=b",
        "https://app.example.com/#/a?utm_source=mail",
    ] {
        let again = answer(&session, &writer(), same);
        assert!(again.told.is_none(), "{same}");
    }
}

#[test]
fn a_page_with_a_key_is_refused_and_nothing_is_written() {
    let (_kept, session) = opened();
    let before = events(&session);
    for page in [
        "https://app.example.com/invite?token=9fA2kLm83QzXc71VbN40pTrY",
        "https://app.example.com/login?token=9fA2kLm83QzX&next=/home?tab=1",
        "https://app.example.com/back#access_token=9fA2kLm83QzXc71VbN40pTrY",
        "https://ana:Hunter2pass@example.org/x",
    ] {
        let args = from_page(page, None);
        let refused = call(
            &session,
            &passing(&writer()),
            Method::TasksCreate,
            &args,
            &|| false,
        );
        assert_eq!(refused.err().unwrap().why, Refused::Invalid, "{page}");
    }
    assert_eq!(events(&session), before);
}

#[test]
fn a_task_the_person_let_go_is_not_made_again_and_nothing_of_it_is_told() {
    for let_go in [|id| Op::TaskDrop { id }, |id| Op::TaskDelete { id }] {
        let (_kept, session) = opened();
        let id = answer(&session, &writer(), PULL).told.unwrap();
        by_person(&session, let_go(id));

        let written = events(&session);
        let again = answer(&session, &writer(), PULL);
        assert_eq!(again.said, json!({ "id": null, "created": false }));
        assert_eq!(events(&session), written);
    }
}

#[test]
fn one_still_standing_answers_before_a_newer_one_the_person_dropped() {
    let mut state = seated();
    let [first, second] = [(); 2].map(|()| {
        let id = Ulid::generate();
        let mut d = TaskAdd::new("Review", "a0");
        d.source = Some(PULL.to_owned());
        put(&mut state, &person(), Op::TaskAdd { id, d });
        id
    });
    put(
        &mut state,
        &person(),
        Op::TaskDrop {
            id: second.max(first),
        },
    );
    put(
        &mut state,
        &person(),
        Op::TaskDone {
            id: second.min(first),
            filled: false,
        },
    );

    let told = already_there(&state, &passing(&writer()), PULL)
        .unwrap()
        .unwrap()
        .said;
    let standing = second.min(first).to_string();
    assert_eq!(told, json!({ "id": standing, "created": false }));
}

fn add_list(session: &Mutex<Session>, name: &str) -> ListId {
    let id = Ulid::generate();
    let d = ListAdd {
        name: name.into(),
        order: "a1".into(),
        color: None,
    };
    by_person(session, Op::ListAdd { id, d });
    id
}

fn to_list(id: TaskId, list: ListId) -> Op {
    let d = tisty_core::event::TaskMove {
        list: Some(Some(list)),
        ..Default::default()
    };
    Op::TaskMove { id, d }
}

#[test]
fn a_page_makes_a_task_in_the_list_a_plugin_is_kept_to_whatever_others_made_elsewhere() {
    for let_go in [None, Some(|id| Op::TaskDelete { id })] {
        let (_kept, session) = opened();
        let (mine, other) = (add_list(&session, "Mine"), add_list(&session, "Other"));
        let hers = Ulid::generate();
        let mut d = TaskAdd::new("Hers", "a0");
        (d.list, d.source) = (Some(other), Some(PULL.to_owned()));
        by_person(&session, Op::TaskAdd { id: hers, d });
        if let Some(let_go) = let_go {
            by_person(&session, let_go(hers));
        }
        let asks = || {
            let args = from_page(PULL, Some(mine));
            call(
                &session,
                &passing(&only(mine)),
                Method::TasksCreate,
                &args,
                &|| false,
            )
            .unwrap()
        };

        let id = asks().told.unwrap();
        let written = events(&session);
        let again = asks();
        assert_eq!(
            again.said,
            json!({ "id": id.to_string(), "created": false })
        );
        assert_eq!(events(&session), written);
    }
}

#[test]
fn one_the_plugin_made_is_not_made_again_once_the_person_moved_it_away_or_erased_it() {
    let (_kept, session) = opened();
    let (mine, other) = (add_list(&session, "Mine"), add_list(&session, "Other"));
    let args = from_page(PULL, Some(mine));
    let asks = || {
        call(
            &session,
            &passing(&only(mine)),
            Method::TasksCreate,
            &args,
            &|| false,
        )
        .unwrap()
    };
    let id = asks().told.unwrap();
    let mut hers = TaskAdd::new("Hers", "a0");
    (hers.list, hers.source) = (Some(other), Some(PULL.to_owned()));
    let hers = Op::TaskAdd {
        id: Ulid::generate(),
        d: hers,
    };

    for op in [to_list(id, other), Op::TaskDelete { id }, hers] {
        by_person(&session, op);
        let written = events(&session);
        assert_eq!(asks().said, json!({ "id": null, "created": false }));
        assert_eq!(events(&session), written);
    }
}

#[test]
fn a_note_is_not_left_on_a_task_moved_away_or_closed_since_it_was_planned() {
    let (_kept, paths) = stored();
    let (list, task) = seeded(&paths);
    let other = Ulid::generate();
    let d = ListAdd {
        name: "Other".into(),
        order: "a1".into(),
        color: None,
    };
    let mut store = Store::open(paths.store(), person()).unwrap();
    store.write_one(Op::ListAdd { id: other, d }).unwrap();
    store.write_one(to_list(task, list)).unwrap();
    let args = json!({ "task": task.to_string(), "text": "noted" });
    let noted = || {
        let state = replayed(&paths).0;
        planned(
            &state,
            &passing(&only(list)),
            Some(&agent()),
            Method::TasksAddNote,
            &args,
        )
        .unwrap()
    };
    let notes = || replayed(&paths).0.tasks[&task].log.len();

    let closed = noted();
    store
        .write_one(Op::TaskDone {
            id: task,
            filled: false,
        })
        .unwrap();
    let said = written(&paths, &agent(), &passing(&only(list)), closed);
    assert_eq!(said.err().map(|fault| fault.why), Some(Refused::Locked));

    store.write_one(Op::TaskReopen { id: task }).unwrap();
    let moved = noted();
    store.write_one(to_list(task, other)).unwrap();
    let said = written(&paths, &agent(), &passing(&only(list)), moved);
    assert_eq!(said.err().map(|fault| fault.why), Some(Refused::Missing));
    assert_eq!(notes(), 0);

    store.write_one(to_list(task, list)).unwrap();
    written(&paths, &agent(), &passing(&only(list)), noted()).unwrap();
    assert_eq!(notes(), 1);
}

#[test]
fn the_store_is_looked_at_again_before_writing_one_planned_with_old_eyes() {
    let (_kept, paths) = stored();
    let (list, _) = seeded(&paths);
    let state = replayed(&paths).0;
    let two = [(); 2].map(|()| {
        planned(
            &state,
            &passing(&writer()),
            Some(&agent()),
            Method::TasksCreate,
            &from_page(PULL, Some(list)),
        )
        .unwrap()
    });
    let [first, second] =
        two.map(|one| written(&paths, &agent(), &passing(&writer()), one).unwrap());

    let id = first.told.unwrap();
    assert_eq!(
        second.said,
        json!({ "id": id.to_string(), "created": false })
    );
    let from: Vec<TaskId> = replayed(&paths)
        .0
        .tasks
        .values()
        .filter(|task| task.source.as_deref() == Some(PULL))
        .map(|task| task.id)
        .collect();
    assert_eq!(from, [id]);
}

#[test]
fn a_source_is_a_page_over_https_and_goes_in_without_who_follows_it() {
    let mut state = seated();
    for wrong in [
        "http://example.com/a",
        "example.com/a",
        "ana/calendar#7",
        "git@github.com:ana/calendar.git",
        "01JZX3#Vaccinate Rina",
        "7f3a@calendar.example.com",
        "https://",
        "https://example.com/a b",
        "file:///C:/notes.md",
        "https://example.com/invite?token=aaa",
        "",
    ] {
        let fault = fault_of(
            &state,
            &writer(),
            Method::TasksCreate,
            from_page(wrong, None),
        );
        assert_eq!(fault, Fault::invalid("source"), "{wrong}");
    }
    let long = format!("https://example.com/{}", "a".repeat(2000));
    let fault = fault_of(
        &state,
        &writer(),
        Method::TasksCreate,
        from_page(&long, None),
    );
    assert_eq!(fault, Fault::invalid("source"));

    let kept = "https://ana@example.com/a?page=2&utm_source=x";
    let made = run(&mut state, Method::TasksCreate, from_page(kept, None)).named;
    assert_eq!(
        state.tasks[&made].source.as_deref(),
        Some("https://example.com/a?page=2")
    );
}

#[test]
fn asking_for_a_page_that_has_its_task_spends_no_turn_of_the_pace() {
    let (_kept, session) = opened();
    for _ in 0..MOST_AT_A_TIME * 2 {
        answer(&session, &writer(), PULL);
    }
}

fn made_elsewhere(session: &Mutex<Session>, record: &Installed, first: TaskId) -> TaskId {
    let root = held(session).paths.store().to_owned();
    let added = tisty_core::store::read_all(&root)
        .unwrap()
        .into_iter()
        .find_map(|event| match event.op {
            Op::TaskAdd { id, d } if id == first => Some(d),
            _ => None,
        })
        .unwrap();
    let copy = Ulid::from_parts((1 << 48) - 1, 1);
    Store::open(root, DeviceId("dev_other".into()))
        .unwrap()
        .speaking_through(Some(tisty_core::agent::through_plugin(&record.id)))
        .write_one(Op::TaskAdd { id: copy, d: added })
        .unwrap();
    held(session).reload().ok().unwrap();
    assert_eq!(held(session).state.tasks[&copy].twin_of, Some(first));
    copy
}

#[test]
fn a_task_with_steps_made_through_the_store_of_two_computers_is_shown_once() {
    let mut all = Vec::new();
    for who in [agent(), DeviceId("dev_agent_two".into())] {
        let (_tmp, paths) = stored();
        seeded(&paths);
        let (state, _) = replayed(&paths);
        let mut args = from_page(PULL, None);
        args["steps"] = json!(["read", "answer"]);
        let said = planned(
            &state,
            &passing(&writer()),
            Some(&who),
            Method::TasksCreate,
            &args,
        )
        .unwrap();
        written(&paths, &who, &passing(&writer()), said).unwrap();
        all.extend(replayed(&paths).1);
    }
    all.sort_by_key(|one| one.timestamp);

    assert_eq!(State::replay(&all).copies().len(), 1);
}

#[test]
fn a_note_on_the_copy_by_its_id_lands_and_sets_it_apart() {
    let (_kept, session) = opened();
    let first = answer(&session, &writer(), PULL).told.unwrap();
    let copy = made_elsewhere(&session, &writer(), first);

    let args = json!({"task": copy.to_string(), "text": "seen on the other computer"});
    let said = call(
        &session,
        &passing(&writer()),
        Method::TasksAddNote,
        &args,
        &|| false,
    )
    .unwrap();

    assert_eq!(said.told, Some(copy));
    held(&session).reload().ok().unwrap();
    let now = held(&session);
    assert_eq!(now.state.tasks[&copy].twin_of, None);
    assert_eq!(now.state.tasks[&copy].journal().count(), 1);
}

#[test]
fn asking_again_for_a_page_made_twice_answers_the_task_that_is_shown() {
    let (_kept, session) = opened();
    let first = answer(&session, &writer(), PULL).told.unwrap();
    made_elsewhere(&session, &writer(), first);
    let done = held(&session)
        .state
        .completing(first, jiff::Timestamp::now().in_tz("UTC").unwrap());
    for op in done {
        by_person(&session, op);
    }
    held(&session).reload().ok().unwrap();
    let written = events(&session);

    let again = answer(&session, &writer(), PULL);

    assert_eq!(
        again.said,
        json!({ "id": first.to_string(), "created": false })
    );
    assert_eq!(events(&session), written);
}

#[test]
fn a_page_made_twice_and_then_erased_answers_as_one_made_once() {
    let (_kept, session) = opened();
    let first = answer(&session, &writer(), PULL).told.unwrap();
    let copy = made_elsewhere(&session, &writer(), first);
    let gone = tisty_core::task_docs::erased_with(&held(&session).state, first);
    for op in gone {
        by_person(&session, op);
    }
    held(&session).reload().ok().unwrap();
    assert!(held(&session).state.is_erased(copy));
    let written = events(&session);

    let again = answer(&session, &writer(), PULL);

    assert_eq!(again.said, json!({ "id": null, "created": false }));
    assert_eq!(events(&session), written);
}

#[cfg(tisty_flag = "plugin_api_next")]
mod made_with_more {
    use super::*;
    use tisty_core::model::{Priority, Tag};

    fn newer() -> Installed {
        ringing(writer())
    }

    fn fault(session: &Mutex<Session>, record: &Installed, args: &Value) -> Option<Fault> {
        call(
            session,
            &passing(record),
            Method::TasksCreate,
            args,
            &|| false,
        )
        .err()
    }

    #[test]
    fn a_new_task_keeps_its_priority_its_tags_once_and_its_reminders_once_and_in_order() {
        let (_tmp, session) = opened();
        let args = json!({
            "title": "water",
            "priority": "decide",
            "tags": ["Kitchen", "plants", "Kitchen"],
            "reminders": ["2026-12-24T09:00", "2026-12-21T18:30", "2026-12-24T09:00"],
        });

        let made = asked_of(&session, &newer(), Method::TasksCreate, args).unwrap();

        let id: TaskId = made["id"].as_str().unwrap().parse().unwrap();
        let mut now = held(&session);
        now.reload().ok().unwrap();
        let task = &now.state.tasks[&id];
        assert_eq!(task.priority, Priority::Decide);
        assert_eq!(
            task.tags,
            [Tag::new("Kitchen").unwrap(), Tag::new("plants").unwrap()]
        );
        let rings: Vec<String> = task
            .reminders
            .iter()
            .map(|one| one.at.to_string())
            .collect();
        assert_eq!(rings, ["2026-12-21T18:30:00", "2026-12-24T09:00:00"]);
        assert!(
            task.reminders
                .iter()
                .all(|one| one.has_time && one.floating)
        );
    }

    #[test]
    fn a_new_task_with_none_of_them_has_no_priority_no_tags_and_rings_never() {
        let (_tmp, session) = opened();

        let made = asked_of(
            &session,
            &newer(),
            Method::TasksCreate,
            json!({"title": "water", "tags": [], "reminders": []}),
        )
        .unwrap();

        let id: TaskId = made["id"].as_str().unwrap().parse().unwrap();
        let mut now = held(&session);
        now.reload().ok().unwrap();
        let task = &now.state.tasks[&id];
        assert_eq!(task.priority, Priority::Unset);
        assert!(task.tags.is_empty() && task.reminders.is_empty());
    }

    #[test]
    fn a_reminder_with_no_hour_and_a_tag_that_is_no_word_are_refused_by_name_and_write_nothing() {
        let (_tmp, session) = opened();
        let before = events(&session);
        for (field, said) in [
            ("reminders", json!(["2026-12-21T09:00", "2026-12-22"])),
            ("tags", json!(["!!"])),
            ("tags", json!(["1234"])),
            ("tags", json!(["home", ""])),
        ] {
            let mut args = json!({"title": "water"});
            args[field] = said;

            let got = fault(&session, &newer(), &args);

            assert_eq!(got, Some(Fault::invalid(field)), "{args}");
        }
        assert_eq!(events(&session), before);
    }

    #[test]
    fn a_new_task_that_rings_needs_the_permission_to_show_notices() {
        let (_tmp, session) = opened();
        let before = events(&session);
        let silent = super::newer(writer());
        let rings = json!({"title": "water", "reminders": ["2026-12-21T09:00"]});

        let lacks = lacks::of(&silent, "notices.show");
        assert_eq!(fault(&session, &silent, &rings), Some(lacks.into()));
        assert_eq!(events(&session), before);

        let plain = json!({"title": "water", "priority": "do", "reminders": []});
        assert_eq!(fault(&session, &silent, &plain), None);
    }

    #[test]
    fn a_plugin_made_for_the_first_minor_is_refused_each_newer_argument_by_name() {
        let (_tmp, session) = opened();
        let before = events(&session);
        for (field, said) in [
            ("priority", json!("do")),
            ("tags", json!([])),
            ("reminders", json!(["2026-12-21T09:00"])),
        ] {
            let mut args = json!({"title": "water"});
            args[field] = said;

            let got = fault(&session, &writer(), &args);

            assert_eq!(got, Some(Fault::invalid(field)), "{args}");
        }
        assert_eq!(events(&session), before);
    }
}
