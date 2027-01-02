use std::collections::BTreeMap;
use std::sync::Mutex;

use jiff::Timestamp;
use serde_json::{Map, Value, json};
use tisty_core::api::documents::policy;
use tisty_core::event::{self, DocAdd, Filed, FolderAdd, ListAdd, OWN, TaskAdd, TaskMove};
use tisty_core::pen::Pen;
use tisty_core::{DeviceId, Event, Op, Paths};
use tisty_plugin::manifest::Reach;
use tisty_plugin::record::{Grant, Installed};
use tisty_plugin::trust::Provenance;
use ulid::Ulid;

use super::*;
use crate::plugins::door::bridge::call_until;
use crate::plugins::door::pass::testing::passing;
use crate::plugins::kept::synced::whose;

const OWN_ONLY: &[&str] = &["store.own", "tasks.read", "docs.read"];
const SYNCED_ONLY: &[&str] = &["store.synced", "tasks.read", "docs.read"];
const BOTH: &[&str] = &["store.own", "store.synced", "tasks.read", "docs.read"];

fn board(permissions: &[&str]) -> Installed {
    let granted: Vec<Grant> = permissions
        .iter()
        .map(|id| Grant {
            id: (*id).to_owned(),
            required: true,
            reach: Reach::Everything,
            within: None,
        })
        .collect();
    Installed {
        id: "kanban-board".to_owned(),
        name: "Kanban".to_owned(),
        version: "1.0.0".to_owned(),
        api: "1.1.0".to_owned(),
        print: "abc".to_owned(),
        provenance: Provenance::Loose,
        sealed_by: None,
        declared: granted.clone(),
        granted,
        guides: BTreeMap::new(),
        linked: Vec::new(),
        stated: tisty_plugin::runs::Stated::default(),
    }
}

fn published() -> Installed {
    Installed {
        provenance: Provenance::Listed,
        ..board(BOTH)
    }
}

fn chosen(permission: &str, within: Ulid) -> Installed {
    let mut record = board(BOTH);
    for grant in &mut record.granted {
        if grant.id == permission {
            grant.within = Some(within.to_string());
        }
    }
    record
}

fn declared(permission: &str, reach: Reach) -> Installed {
    let mut record = board(BOTH);
    for grant in record.granted.iter_mut().chain(record.declared.iter_mut()) {
        if grant.id == permission {
            grant.reach = reach.clone();
        }
    }
    record
}

struct Room {
    session: Mutex<Session>,
    _tmp: tempfile::TempDir,
}

impl Room {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::new(tmp.path().join("data"), tmp.path().join("config"));
        std::fs::create_dir_all(paths.docs()).unwrap();
        Self {
            session: Mutex::new(Session::at(paths).unwrap()),
            _tmp: tmp,
        }
    }

    fn commit(&self, op: Op) {
        held(&self.session).commit(op).unwrap();
    }

    fn list_of_tasks(&self) -> Ulid {
        let id = Ulid::generate();
        let d = ListAdd {
            name: "Home".into(),
            order: "a0".into(),
            color: None,
        };
        self.commit(Op::ListAdd { id, d });
        id
    }

    fn task(&self, list: Option<Ulid>) -> Ulid {
        let id = Ulid::generate();
        let mut d = TaskAdd::new("Card", "a0");
        d.list = list;
        self.commit(Op::TaskAdd { id, d });
        id
    }

    fn folder(&self) -> Ulid {
        let id = Ulid::generate();
        let d = FolderAdd {
            name: "F".into(),
            order: "a0".into(),
            parent: None,
            icon: None,
            color: None,
            computer: None,
        };
        self.commit(Op::FolderAdd { id, d });
        id
    }

    fn doc(&self) -> (Ulid, String) {
        let id = Ulid::generate();
        let file = {
            let now = held(&self.session);
            tisty_core::docs::create(&now.paths.docs(), &now.config.device_id, "Words")
                .unwrap()
                .id
        };
        let d = DocAdd {
            file: file.clone(),
            order: "a0".into(),
            ..DocAdd::default()
        };
        self.commit(Op::DocAdd { id, d });
        (id, file)
    }

    fn moved(&self, id: Ulid, folder: Option<Ulid>, page_of: Option<Ulid>) {
        let d = Filed {
            folder: folder.map(Some),
            page_of: page_of.map(Some),
            order: Some("a0".into()),
        };
        self.commit(Op::DocMove { id, d });
    }

    fn call(&self, record: &Installed, method: Method, args: Value) -> Result<Value, Fault> {
        call_until(&self.session, record, method, &args, &|| false)
    }

    fn set(&self, record: &Installed, args: Value) -> Result<Value, Fault> {
        self.call(record, Method::StoreSet, args)
    }

    fn get(&self, record: &Installed, args: Value) -> Value {
        self.call(record, Method::StoreGet, args).unwrap()["value"].clone()
    }

    fn all(&self, record: &Installed, args: Value) -> Value {
        super::all(&self.session, &passing(record), &args).unwrap()
    }

    fn private(&self) -> std::path::PathBuf {
        held(&self.session).paths.private()
    }

    fn loose_local_keys(&self, record: &Installed) -> usize {
        let all = self.all(record, json!({}));
        let mut seen = 0;
        let mut page = all;
        loop {
            let items = page["items"].as_array().unwrap();
            seen += items
                .iter()
                .filter(|one| one["of"].is_null() && one["synced"] == false)
                .count();
            match page["next"].as_str() {
                Some(next) => page = self.all(record, json!({ "after": next })),
                None => return seen,
            }
        }
    }

    fn local_bytes(&self, id: &str) -> usize {
        let private = self.private();
        let length = |at: std::path::PathBuf| std::fs::metadata(at).map_or(0, |one| one.len());
        let named = length(crate::plugins::kept::own::file(&private, id));
        let beside = length(crate::plugins::kept::own::aside(&private, id));
        usize::try_from(named + beside).unwrap()
    }

    fn filled_names(&self, keys: usize, value: &str) {
        let all: Map<String, Value> = (0..keys)
            .map(|n| (format!("n{n:04}"), json!(value)))
            .collect();
        let at = crate::plugins::kept::own::file(&self.private(), "kanban-board");
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, serde_json::to_vec(&all).unwrap()).unwrap();
    }

    fn kept_on(&self, of: &Value) {
        for (key, sync) in [("far", true), ("near", false)] {
            let args = json!({"key": key, "value": "hidden-words", "of": of, "sync": sync});
            self.set(&board(BOTH), args).unwrap();
        }
    }

    fn told_of(&self, record: &Installed, of: &Value) -> Vec<String> {
        let mut said = Vec::new();
        for key in ["far", "near", "never"] {
            let named = json!({"key": key, "of": of});
            for method in [Method::StoreGet, Method::StoreDelete] {
                said.push(format!("{:?}", self.call(record, method, named.clone())));
            }
            for sync in [json!(true), json!(false), Value::Null] {
                let mut args = json!({"key": key, "value": 0, "of": of});
                if !sync.is_null() {
                    args["sync"] = sync;
                }
                said.push(format!("{:?}", self.set(record, args)));
            }
        }
        for synced in [json!({"of": of}), json!({"of": of, "synced": true})] {
            said.push(format!(
                "{:?}",
                self.call(record, Method::StoreList, synced)
            ));
        }
        said
    }

    fn assert_as_if_never_there(&self, record: &Installed, of: &Value, never: &Value, case: &str) {
        assert_eq!(
            self.told_of(record, of),
            self.told_of(record, never),
            "{case}"
        );
        let all = self.all(record, json!({})).to_string();
        assert!(!all.contains("hidden-words"), "{case}: {all}");
    }
}

fn why(said: Result<Value, Fault>) -> Refused {
    said.unwrap_err().why
}

fn nowhere_doc() -> Value {
    json!({"doc": "none-0000"})
}

fn nowhere_entry() -> Value {
    json!({"doc": "none-0000", "entry": "e1"})
}

#[test]
fn a_document_locked_archived_or_thrown_out_after_keeping_is_as_if_never_there() {
    let room = Room::new();
    let record = board(BOTH);
    let shelf = room.folder();
    let (locked, locked_file) = room.doc();
    let (mother, _) = room.doc();
    let (page, page_file) = room.doc();
    let (archived, archived_file) = room.doc();
    let (shelved, shelved_file) = room.doc();
    let (thrown, thrown_file) = room.doc();
    room.moved(page, None, Some(mother));
    room.moved(shelved, Some(shelf), None);
    let cases = [
        ("locked", locked_file),
        ("page of locked", page_file),
        ("archived", archived_file),
        ("archived folder", shelved_file),
        ("trash", thrown_file),
    ];
    for (case, file) in &cases {
        for of in [json!({"doc": file}), json!({"doc": file, "entry": "e1"})] {
            room.kept_on(&of);
            assert_eq!(
                room.get(&record, json!({"key": "far", "of": of})),
                "hidden-words",
                "{case}"
            );
        }
    }
    room.commit(Op::DocLock { id: locked });
    room.commit(Op::DocLock { id: mother });
    room.commit(Op::DocArchive { id: archived });
    room.commit(Op::FolderArchive { id: shelf });
    room.commit(Op::DocTrash {
        id: thrown,
        with: None,
    });
    for (case, file) in &cases {
        room.assert_as_if_never_there(&record, &json!({"doc": file}), &nowhere_doc(), case);
        let entry = json!({"doc": file, "entry": "e1"});
        room.assert_as_if_never_there(&record, &entry, &nowhere_entry(), case);
    }
    assert_eq!(room.all(&record, json!({}))["items"], json!([]));
}

#[test]
fn a_task_moved_hidden_or_dropped_after_keeping_is_as_if_never_there() {
    let room = Room::new();
    let (home, away) = (room.list_of_tasks(), room.list_of_tasks());
    let moved = room.task(Some(home));
    let hidden = room.task(Some(home));
    let dropped = room.task(Some(home));
    let records = [
        chosen("tasks.read", home),
        declared("tasks.read", Reach::List(home.to_string())),
    ];
    for id in [moved, hidden, dropped] {
        let of = json!({"task": id});
        room.kept_on(&of);
        for record in &records {
            assert_eq!(
                room.get(record, json!({"key": "far", "of": of})),
                "hidden-words"
            );
        }
    }
    let d = TaskMove {
        list: Some(Some(away)),
        order: None,
        part_of: None,
    };
    room.commit(Op::TaskMove { id: moved, d });
    room.commit(Op::TaskHide { id: hidden });
    room.commit(Op::TaskDrop { id: dropped });
    let never = json!({"task": Ulid::generate()});
    for record in &records {
        for (case, id) in [("moved", moved), ("hidden", hidden), ("dropped", dropped)] {
            room.assert_as_if_never_there(record, &json!({"task": id}), &never, case);
        }
        assert_eq!(room.all(record, json!({}))["items"], json!([]));
    }
}

#[test]
fn what_is_outside_the_chosen_or_declared_folder_is_as_if_never_there() {
    let room = Room::new();
    let (mine, other) = (room.folder(), room.folder());
    let (doc, file) = room.doc();
    room.moved(doc, Some(mine), None);
    let records = [
        chosen("docs.read", mine),
        declared("docs.read", Reach::Folder(mine.to_string())),
    ];
    let of = json!({"doc": file});
    room.kept_on(&of);
    room.kept_on(&json!({"folder": other}));
    for record in &records {
        assert_eq!(
            room.get(record, json!({"key": "far", "of": of})),
            "hidden-words"
        );
    }
    room.moved(doc, Some(other), None);
    let never = json!({"folder": Ulid::generate()});
    for record in &records {
        room.assert_as_if_never_there(record, &of, &nowhere_doc(), "moved out");
        room.assert_as_if_never_there(record, &json!({"folder": other}), &never, "other folder");
    }
}

#[test]
fn an_oddly_shaped_of_answers_the_same_for_what_is_out_of_reach_and_what_is_not_there() {
    let room = Room::new();
    let record = board(BOTH);
    let (doc, file) = room.doc();
    room.commit(Op::DocLock { id: doc });
    let task = room.task(None);
    let shapes = |doc: &str| {
        [
            json!({"doc": doc, "version": "v1"}),
            json!({"doc": doc, "version": null}),
            json!({"doc": doc, "entry": null}),
            json!({"doc": doc, "entry": "a\tb"}),
            json!({"doc": doc, "entry": "x".repeat(21)}),
            json!({"doc": doc, "task": task}),
            json!({"doc": format!(" {doc} ")}),
            json!({"own": doc}),
            json!([doc]),
            Value::Null,
        ]
    };
    for (real, never) in shapes(&file).iter().zip(shapes("none-0000").iter()) {
        let ask = |of: &Value| {
            let args = json!({"key": "k", "of": of});
            format!("{:?}", room.call(&record, Method::StoreGet, args))
        };
        assert_eq!(ask(real), ask(never), "{real}");
    }
    let drawer = json!({"key": "union", "drawer": "mirror"});
    assert_eq!(
        why(room.call(&record, Method::StoreGet, drawer)),
        Refused::Invalid
    );
}

#[test]
fn a_loose_key_spelled_like_a_thing_or_a_cursor_reaches_nothing_hung() {
    let room = Room::new();
    let record = board(BOTH);
    let task = room.task(None);
    let (doc, file) = room.doc();
    room.kept_on(&json!({"task": task}));
    room.kept_on(&json!({"doc": file}));
    room.commit(Op::DocLock { id: doc });
    let keys = [
        format!("doc:{doc}"),
        format!("task:{task}"),
        "-".to_owned(),
        "far ".to_owned(),
        " far".to_owned(),
    ];
    for key in &keys {
        assert_eq!(room.get(&record, json!({"key": key})), Value::Null, "{key}");
        let gone = room.call(&record, Method::StoreDelete, json!({"key": key}));
        assert_eq!(gone.unwrap(), json!({"deleted": false}), "{key}");
    }
    let tabbed = json!({"key": format!("x\tdoc:{doc}")});
    assert_eq!(
        why(room.call(&record, Method::StoreGet, tabbed)),
        Refused::Invalid
    );
    for after in [
        format!("doc:{doc}"),
        format!("doc:{doc}\t"),
        "-".into(),
        "z".into(),
    ] {
        let page = room.all(&record, json!({ "after": after }));
        assert!(!page.to_string().contains(&file), "{after}: {page}");
        assert!(page["next"].is_null(), "{after}");
    }
}

#[test]
fn with_only_store_own_deleting_a_synced_name_says_nothing_and_leaves_it() {
    let room = Room::new();
    let (own, both) = (board(OWN_ONLY), board(BOTH));
    let task = json!({"task": room.task(None)});
    for of in [Value::Null, task] {
        let mut args = json!({"key": "far", "value": 1, "sync": true});
        let mut named = json!({"key": "far"});
        if !of.is_null() {
            args["of"] = of.clone();
            named["of"] = of.clone();
        }
        room.set(&both, args).unwrap();
        let gone = room.call(&own, Method::StoreDelete, named.clone());
        assert_eq!(gone.unwrap(), json!({"deleted": false}));
        assert_eq!(room.get(&both, named), 1);
    }
}

#[test]
fn with_only_store_own_a_full_store_of_names_does_not_say_which_names_are_synced() {
    let room = Room::new();
    let (own, both) = (board(OWN_ONLY), board(BOTH));
    room.set(&both, json!({"key": "far", "value": 1, "sync": true}))
        .unwrap();
    room.filled_names(1000, "x");
    let synced_elsewhere = room.set(&own, json!({"key": "far", "value": 2}));
    let never_kept = room.set(&own, json!({"key": "nowhere", "value": 2}));
    assert_eq!(synced_elsewhere, never_kept);
}

#[test]
fn going_to_the_others_and_back_does_not_pass_the_thousand_names_of_this_computer() {
    let room = Room::new();
    let both = board(BOTH);
    room.filled_names(1000, "x");
    let plain = json!({"key": "more", "value": 1});
    assert_eq!(why(room.set(&both, plain)), Refused::Full);
    for n in 0..3 {
        let key = format!("more{n}");
        let there = json!({"key": key, "value": 1, "sync": true});
        room.set(&both, there).unwrap();
        let back = json!({"key": key, "value": 1, "sync": false});
        let _ = room.set(&both, back);
    }
    assert!(
        room.loose_local_keys(&both) <= 1000,
        "loose local names: {}",
        room.loose_local_keys(&both)
    );
}

#[test]
fn going_to_the_others_and_back_does_not_pass_the_megabyte_of_this_computer() {
    let room = Room::new();
    let both = board(BOTH);
    room.filled_names(16, &"x".repeat(65_000));
    for n in 0..8 {
        let key = format!("more{n}");
        let value = "y".repeat(16_000);
        let there = json!({"key": key, "value": value, "sync": true});
        room.set(&both, there).unwrap();
        let back = json!({"key": key, "value": value, "sync": false});
        let _ = room.set(&both, back);
    }
    let bytes = room.local_bytes(&both.id);
    assert!(bytes <= 1024 * 1024 + 1024, "loose local bytes: {bytes}");
}

#[test]
fn a_value_past_the_synced_limit_is_not_moved_to_the_others_and_stays_here() {
    let room = Room::new();
    let both = board(BOTH);
    let big = "x".repeat(20_000);
    room.set(&both, json!({"key": "big", "value": big}))
        .unwrap();
    let there = json!({"key": "big", "value": big, "sync": true});
    assert_eq!(why(room.set(&both, there)), Refused::TooBig);
    assert_eq!(room.get(&both, json!({"key": "big"})), big);
    assert_eq!(
        room.get(&board(SYNCED_ONLY), json!({"key": "big"})),
        Value::Null
    );
}

fn written_until_refused(room: &Room, of: &Value, most: usize) -> Option<usize> {
    let both = board(BOTH);
    let words = "x".repeat(16_000);
    (0..most).find(|n| {
        let value = format!("{n}{words}");
        let args = json!({"key": "k", "value": value, "of": of, "sync": true});
        match room.set(&both, args) {
            Ok(_) => false,
            Err(fault) => {
                assert_eq!(fault.why, Refused::Full);
                true
            }
        }
    })
}

#[test]
fn the_four_megabytes_a_day_hold_through_store_set_on_a_closed_task_too() {
    let room = Room::new();
    let task = room.task(None);
    room.commit(Op::TaskDone {
        id: task,
        filled: false,
    });
    assert!(
        !held(&room.session).state.tasks[&task].is_open(),
        "premise: closed"
    );
    let stopped = written_until_refused(&room, &json!({"task": task}), 300);
    assert!(stopped.is_some_and(|at| at < 263), "{stopped:?}");
}

#[test]
fn the_four_megabytes_a_day_hold_when_another_computer_s_clock_is_ahead() {
    let room = Room::new();
    let task = room.task(None);
    let ahead = Timestamp::now()
        .checked_add(jiff::SignedDuration::from_hours(48))
        .unwrap();
    let other = {
        let now = held(&room.session);
        let data = now.paths.data().to_path_buf();
        let config = data.parent().unwrap().join("other-config");
        Paths::new(data, config)
    };
    {
        let mut far = Session::at(other).unwrap();
        let by = far.store.device().clone();
        let d = TaskAdd::new("From ahead", "a1");
        let id = Ulid::generate();
        let event = Event::new(by, ahead, Op::TaskAdd { id, d });
        far.store.write_event(&event).unwrap();
    }
    let stopped = written_until_refused(&room, &json!({"task": task}), 300);
    let written_at = {
        let now = held(&room.session);
        let drawer = now.state.plugin_data.drawer(&whose(&board(BOTH)), OWN);
        drawer.unwrap().values().next().unwrap().at
    };
    assert!(
        written_at > ahead,
        "premise: {written_at} is not after {ahead}"
    );
    assert!(
        stopped.is_some(),
        "300 writes of 16 KB in one day, none refused"
    );
}

#[test]
fn a_document_the_person_s_rules_hide_from_plugins_is_as_if_never_there() {
    let room = Room::new();
    let record = board(BOTH);
    let id = Ulid::generate();
    let file = "dev_a-ideas".to_owned();
    let docs = held(&room.session).paths.docs();
    std::fs::write(
        docs.join(format!("{file}.md")),
        "---\nview: notes\nbrainstorm: on\n---\n\n# Ideas\n",
    )
    .unwrap();
    let said = tisty_core::event::Said {
        brainstorm: true,
        ..Default::default()
    };
    let d = DocAdd {
        file: file.clone(),
        order: "a0".into(),
        said: Some(said),
        ..DocAdd::default()
    };
    room.commit(Op::DocAdd { id, d });
    let of = json!({"doc": file});
    let entry = json!({"doc": file, "entry": "e1"});
    room.kept_on(&of);
    room.kept_on(&entry);
    assert_eq!(
        room.get(&record, json!({"key": "far", "of": of})),
        "hidden-words"
    );

    let rule = Event::new(
        DeviceId("dev_a".into()),
        policy::POLICY_FROM + jiff::SignedDuration::from_hours(1),
        Op::DocPolicy(policy::Declared {
            kind: "ideas".into(),
            d: policy::Word::from(json!({"plugins": "hidden"})),
        }),
    );
    std::sync::Arc::make_mut(&mut held(&room.session).state).apply(&rule);
    let read = room.call(&record, Method::DocsGet, json!({"id": file}));
    assert_eq!(why(read), Refused::Missing, "premise: the rule hides it");

    room.assert_as_if_never_there(&record, &of, &nowhere_doc(), "hidden by rule");
    room.assert_as_if_never_there(&record, &entry, &nowhere_entry(), "hidden by rule");
    assert_eq!(room.all(&record, json!({}))["items"], json!([]));
}

#[test]
fn a_published_version_put_over_one_installed_by_hand_goes_on_with_what_it_kept_and_sends_none_of_it()
 {
    let room = Room::new();
    let (loose, listed) = (board(BOTH), published());
    room.set(&loose, json!({"key": "far", "value": 1, "sync": true}))
        .unwrap();
    assert_eq!(room.get(&listed, json!({"key": "far"})), Value::Null);
    crate::plugins::kept::synced::turned(&held(&room.session), &loose, &listed).unwrap();
    assert_eq!(room.get(&listed, json!({"key": "far"})), 1);
    let sent = room.call(&listed, Method::StoreList, json!({"synced": true}));
    assert_eq!(sent.unwrap()["items"], json!([]));
}

#[test]
fn what_is_written_here_with_no_leave_to_sync_outlives_a_clock_ahead() {
    let ahead = Timestamp::now()
        .checked_add(jiff::SignedDuration::from_hours(1))
        .unwrap();
    let (both, own) = (board(BOTH), board(OWN_ONLY));
    for (hung, late) in [(false, false), (true, false), (false, true), (true, true)] {
        let case = format!("of a task: {hung}, heard with no leave: {late}");
        let room = Room::new();
        let task = room.task(None);
        let with = |mut args: Value| {
            if hung {
                args["of"] = json!({ "task": task });
            }
            args
        };
        let d = tisty_core::event::OwnKept {
            whose: whose(&both),
            drawer: OWN.to_owned(),
            of: hung.then_some(event::Thing::Task(task)),
            key: "zoom".to_owned(),
            value: Some(json!("theirs")),
        };
        let theirs = Event::new(DeviceId("dev_ahead".into()), ahead, Op::OwnKept { d });
        let heard = || std::sync::Arc::make_mut(&mut held(&room.session).state).apply(&theirs);
        let turned =
            |was, now| crate::plugins::kept::synced::turned(&held(&room.session), was, now);
        let zoom = |record| room.get(record, with(json!({ "key": "zoom" })));

        if !late {
            heard();
        }
        turned(&both, &own).unwrap();
        if late {
            heard();
        }
        let before = if late { Value::Null } else { json!("theirs") };
        assert_eq!(zoom(&own), before, "{case}");
        for value in ["mine, later", "mine, last"] {
            let args = with(json!({ "key": "zoom", "value": value }));
            room.set(&own, args).unwrap();
            assert_eq!(zoom(&own), value, "{case}");
        }
        turned(&own, &both).unwrap();
        assert_eq!(zoom(&both), "mine, last", "{case}");
        turned(&both, &own).unwrap();
        assert_eq!(zoom(&own), "mine, last", "{case}");
    }
}
