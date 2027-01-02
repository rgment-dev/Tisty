use std::collections::BTreeMap;
use std::sync::Mutex;

use jiff::Timestamp;
use serde_json::{Value, json};
use tisty_core::Op;
use tisty_core::Paths;
use tisty_core::event::{DocAdd, FolderAdd, OWN, OwnKept, TaskAdd};
use tisty_plugin::manifest::Reach;
use tisty_plugin::record::{Grant, Installed};
use tisty_plugin::trust::Provenance;
use ulid::Ulid;

use super::*;
use crate::plugins::door::bridge::{answer_in, call_until};
use crate::plugins::door::pass::testing::passing;
use crate::plugins::kept::aside;
use crate::plugins::kept::stored::Store;
use crate::plugins::kept::synced::whose;

const OWN_ONLY: &[&str] = &["store.own", "tasks.read", "docs.read"];
const SYNCED_ONLY: &[&str] = &["store.synced", "tasks.read", "docs.read"];
const BOTH: &[&str] = &["store.own", "store.synced", "tasks.read", "docs.read"];

fn plugin(id: &str, permissions: &[&str]) -> Installed {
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
        id: id.to_owned(),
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

fn board(permissions: &[&str]) -> Installed {
    plugin("kanban-board", permissions)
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

    fn task(&self) -> Ulid {
        let id = Ulid::generate();
        let d = TaskAdd::new("Card", "a0");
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

    fn call(&self, record: &Installed, method: Method, args: Value) -> Result<Value, Fault> {
        call_until(&self.session, record, method, &args, &|| false)
    }

    fn set(&self, record: &Installed, args: Value) -> Result<Value, Fault> {
        self.call(record, Method::StoreSet, args)
    }

    fn get(&self, record: &Installed, args: Value) -> Value {
        self.call(record, Method::StoreGet, args).unwrap()["value"].clone()
    }

    fn list(&self, record: &Installed, args: Value) -> Value {
        self.call(record, Method::StoreList, args).unwrap()["items"].clone()
    }

    fn all(&self, record: &Installed, args: Value) -> Value {
        super::all(&self.session, &passing(record), &args).unwrap()
    }

    fn private(&self) -> std::path::PathBuf {
        held(&self.session).paths.private()
    }

    fn logged(&self, drawer: &str) -> usize {
        self.logged_in(&board(&[]), drawer)
    }

    fn logged_in(&self, record: &Installed, drawer: &str) -> usize {
        let now = held(&self.session);
        now.state.plugin_data.usage(&whose(record), drawer).keys
    }

    fn logged_of(&self, record: &Installed) -> usize {
        let now = held(&self.session);
        now.state.plugin_data.usage(&whose(record), OWN).keys
    }
}

fn why(said: Result<Value, Fault>) -> Refused {
    said.unwrap_err().why
}

#[test]
fn what_is_kept_as_before_stays_on_this_computer_in_the_file_an_earlier_release_reads() {
    let room = Room::new();
    let one = board(BOTH);
    room.set(&one, json!({"key": "zoom", "value": 2})).unwrap();
    assert_eq!(room.get(&one, json!({"key": "zoom"})), 2);
    assert_eq!(room.list(&one, json!({})), json!(["zoom"]));
    assert_eq!(room.list(&one, json!({"synced": true})), json!([]));
    assert_eq!(room.logged("own"), 0);
    let kept = std::fs::read(crate::plugins::kept::own::file(
        &room.private(),
        "kanban-board",
    ))
    .unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&kept).unwrap(),
        json!({"zoom": 2})
    );
    assert!(!crate::plugins::kept::own::aside(&room.private(), "kanban-board").exists());
}

#[test]
fn what_is_synced_is_in_the_log_and_keeps_going_until_it_is_told_to_stay() {
    let room = Room::new();
    let one = board(BOTH);
    room.set(&one, json!({"key": "zoom", "value": 1})).unwrap();
    room.set(&one, json!({"key": "zoom", "value": 2, "sync": true}))
        .unwrap();
    assert_eq!(room.logged("own"), 1);
    assert_eq!(room.list(&one, json!({"synced": false})), json!([]));
    room.set(&one, json!({"key": "zoom", "value": 3})).unwrap();
    assert_eq!(room.list(&one, json!({"synced": true})), json!(["zoom"]));
    assert_eq!(room.get(&one, json!({"key": "zoom"})), 3);

    room.set(&one, json!({"key": "zoom", "value": 4, "sync": false}))
        .unwrap();
    assert_eq!(room.logged("own"), 0);
    assert_eq!(room.get(&one, json!({"key": "zoom"})), 4);
    room.set(&one, json!({"key": "zoom", "value": 5})).unwrap();
    assert_eq!(room.get(&one, json!({"key": "zoom"})), 5);
    assert_eq!(room.list(&one, json!({"synced": false})), json!(["zoom"]));
}

#[test]
fn what_travels_says_when_it_was_written_and_what_stays_here_does_not() {
    let room = Room::new();
    let one = board(BOTH);
    let when = || Store::of(&one).wrote(&held(&room.session).state, "zoom");
    room.set(&one, json!({"key": "zoom", "value": 1})).unwrap();
    assert_eq!(when(), None);
    let before = Timestamp::now();
    room.set(&one, json!({"key": "zoom", "value": 2, "sync": true}))
        .unwrap();
    assert!(when().is_some_and(|at| at >= before));
}

#[test]
fn deleting_takes_it_from_everywhere_and_says_whether_there_was_any() {
    let room = Room::new();
    let one = board(BOTH);
    let task = json!({"task": room.task()});
    for of in [json!(null), task] {
        for sync in [true, false] {
            let mut args = json!({"key": "column", "value": "doing", "sync": sync});
            let mut named = json!({"key": "column"});
            if !of.is_null() {
                args["of"] = of.clone();
                named["of"] = of.clone();
            }
            room.set(&one, args).unwrap();
            let gone = room.call(&one, Method::StoreDelete, named.clone()).unwrap();
            assert_eq!(gone, json!({"deleted": true}));
            assert_eq!(room.get(&one, named.clone()), Value::Null);
            let gone = room.call(&one, Method::StoreDelete, named).unwrap();
            assert_eq!(gone, json!({"deleted": false}));
        }
    }
    assert_eq!(room.logged("own"), 0);
}

#[test]
fn one_name_hangs_apart_from_each_thing() {
    let room = Room::new();
    let one = board(BOTH);
    let (_, doc) = room.doc();
    let things = [
        json!({"task": room.task()}),
        json!({"doc": doc}),
        json!({"doc": doc, "entry": "e7h2k9m4p1"}),
        json!({"folder": room.folder()}),
    ];
    room.set(&one, json!({"key": "n", "value": "loose"}))
        .unwrap();
    for (n, of) in things.iter().enumerate() {
        let args = json!({"key": "n", "value": n, "of": of, "sync": n % 2 == 0});
        room.set(&one, args).unwrap();
    }
    for (n, of) in things.iter().enumerate() {
        assert_eq!(room.get(&one, json!({"key": "n", "of": of})), n);
        assert_eq!(room.list(&one, json!({"of": of})), json!(["n"]));
    }
    assert_eq!(room.get(&one, json!({"key": "n"})), "loose");
    assert_eq!(room.list(&one, json!({})), json!(["n"]));
}

#[test]
fn all_of_it_comes_in_pages_that_leave_nothing_out_whatever_it_hangs_from() {
    let room = Room::new();
    let one = board(BOTH);
    let (_, doc) = room.doc();
    let long = "x".repeat(15_000);
    let mut kept = 0;
    let folder = json!({"folder": room.folder()});
    let entry = json!({"doc": doc, "entry": "e7h2k9m4p1"});
    for of in [
        json!({"task": room.task()}),
        json!({"doc": doc}),
        entry,
        folder,
    ] {
        for n in 0..12 {
            // One that ends in a space is still itself when a page ends in it.
            let args = json!({"key": format!("k{n} "), "value": long, "of": of});
            room.set(&one, args).unwrap();
            kept += 1;
        }
    }
    for n in 0..12 {
        room.set(&one, json!({"key": format!("k{n} "), "value": long}))
            .unwrap();
        kept += 1;
    }
    let mut seen = std::collections::BTreeSet::new();
    let (mut told, mut pages) = (0, 0);
    let mut args = json!({});
    loop {
        let page = room.all(&one, args);
        for card in page["items"].as_array().unwrap() {
            told += 1;
            seen.insert(format!("{} {}", card["of"], card["key"]));
        }
        pages += 1;
        assert!(pages < 20);
        match page["next"].as_str() {
            Some(next) => args = json!({"after": next}),
            None => break,
        }
    }
    assert!(pages > 1);
    assert_eq!((told, seen.len()), (kept, kept));
    let named = room.all(&one, json!({"key": "k3 "}));
    assert_eq!(named["items"].as_array().unwrap().len(), 5);
}

#[test]
fn with_only_what_travels_nothing_of_this_computer_is_seen_or_touched() {
    let room = Room::new();
    let (own, synced) = (board(OWN_ONLY), board(SYNCED_ONLY));
    let task = json!({"task": room.task()});
    room.set(&own, json!({"key": "secret", "value": 1}))
        .unwrap();
    room.set(&own, json!({"key": "secret", "value": 1, "of": task}))
        .unwrap();
    for named in [
        json!({"key": "secret"}),
        json!({"key": "secret", "of": task}),
    ] {
        assert_eq!(room.get(&synced, named.clone()), Value::Null);
        let gone = room.call(&synced, Method::StoreDelete, named.clone());
        assert_eq!(gone.unwrap(), json!({"deleted": false}));
        assert_eq!(room.get(&own, named), 1);
    }
    assert_eq!(room.list(&synced, json!({})), json!([]));
    assert_eq!(room.all(&synced, json!({}))["items"], json!([]));
    let stays = json!({"key": "a", "value": 1, "sync": false});
    assert_eq!(why(room.set(&synced, stays)), Refused::Denied);

    // The road that knows nothing of what travels never opens the store with it.
    let paths = held(&room.session).paths.clone();
    let state = held(&room.session).state.clone();
    for (method, args) in [
        (Method::StoreGet, json!({"key": "secret"})),
        (Method::StoreList, json!({})),
        (Method::StoreDelete, json!({"key": "secret"})),
        (Method::StoreSet, json!({"key": "secret", "value": 2})),
    ] {
        let said = answer_in(&state, &paths, &synced, method, &args);
        assert!(said.is_err(), "{method:?}");
    }
    assert_eq!(room.get(&own, json!({"key": "secret"})), 1);
}

#[test]
fn without_store_synced_nothing_that_travels_is_seen_or_written() {
    let room = Room::new();
    let (own, both) = (board(OWN_ONLY), board(BOTH));
    room.set(&both, json!({"key": "far", "value": 1, "sync": true}))
        .unwrap();
    assert_eq!(room.get(&own, json!({"key": "far"})), Value::Null);
    assert_eq!(room.all(&own, json!({}))["items"], json!([]));
    let goes = json!({"key": "far", "value": 2, "sync": true});
    assert_eq!(why(room.set(&own, goes)), Refused::Denied);
    room.call(&own, Method::StoreDelete, json!({"key": "far"}))
        .unwrap();
    assert_eq!(room.get(&both, json!({"key": "far"})), 1);
    let none = board(&["tasks.read"]);
    assert_eq!(
        why(room.call(&none, Method::StoreList, json!({}))),
        Refused::Denied
    );
}

#[test]
fn what_it_may_not_read_is_as_if_it_were_not_there() {
    let room = Room::new();
    let (sees, blind) = (board(BOTH), board(&["store.own", "store.synced"]));
    let (_, doc) = room.doc();
    let things = [
        json!({"task": room.task()}),
        json!({"doc": doc}),
        json!({"doc": doc, "entry": "e7h2k9m4p1"}),
        json!({"folder": room.folder()}),
    ];
    for of in &things {
        let args = json!({"key": "n", "value": 1, "of": of, "sync": true});
        room.set(&sees, args.clone()).unwrap();
        assert_eq!(why(room.set(&blind, args)), Refused::Missing);
        for method in [Method::StoreGet, Method::StoreDelete] {
            let said = room.call(&blind, method, json!({"key": "n", "of": of}));
            assert_eq!(why(said), Refused::Missing);
        }
        let said = room.call(&blind, Method::StoreList, json!({"of": of}));
        assert_eq!(why(said), Refused::Missing);
    }
    assert_eq!(room.all(&blind, json!({}))["items"], json!([]));
    assert_eq!(
        room.all(&sees, json!({}))["items"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    let nowhere = json!({"key": "n", "of": {"task": Ulid::generate()}});
    assert_eq!(
        why(room.call(&sees, Method::StoreGet, nowhere)),
        Refused::Missing
    );
    let text = json!({"key": "n", "value": 1, "of": {"doc": doc, "version": "v1"}});
    assert_eq!(why(room.set(&sees, text)), Refused::Invalid);
}

#[test]
fn what_hung_from_a_task_leaves_with_it() {
    let room = Room::new();
    let one = board(BOTH);
    let task = room.task();
    for sync in [true, false] {
        let key = format!("k{sync}");
        let args = json!({"key": key, "value": 1, "of": {"task": task}, "sync": sync});
        room.set(&one, args).unwrap();
    }
    room.commit(Op::TaskDelete { id: task });
    assert_eq!(room.all(&one, json!({}))["items"], json!([]));
    let other = json!({"task": room.task()});
    room.set(&one, json!({"key": "n", "value": 1, "of": other}))
        .unwrap();
    let kept = aside::read(&room.private(), &one.id).unwrap();
    assert_eq!(kept.all().count(), 1);
}

#[test]
fn a_plugin_reaches_no_drawer_of_tisty_s_and_nothing_of_another() {
    let room = Room::new();
    let one = board(BOTH);
    room.commit(Op::OwnKept {
        d: OwnKept {
            whose: whose(&one),
            drawer: "mirror".to_owned(),
            of: None,
            key: "union".to_owned(),
            value: Some(json!("x")),
        },
    });
    assert_eq!(room.get(&one, json!({"key": "union"})), Value::Null);
    assert_eq!(room.list(&one, json!({})), json!([]));
    assert_eq!(room.all(&one, json!({}))["items"], json!([]));
    room.call(&one, Method::StoreDelete, json!({"key": "union"}))
        .unwrap();
    room.set(&one, json!({"key": "union", "value": 1, "sync": true}))
        .unwrap();
    room.set(&one, json!({"key": "union", "value": 1, "sync": false}))
        .unwrap();
    assert_eq!((room.logged("mirror"), room.logged("own")), (1, 0));

    room.set(&one, json!({"key": "far", "value": 1, "sync": true}))
        .unwrap();
    let published = Installed {
        provenance: Provenance::Listed,
        ..board(BOTH)
    };
    let other = plugin("other-board", BOTH);
    for stranger in [published, other] {
        assert_eq!(room.get(&stranger, json!({"key": "far"})), Value::Null);
    }
}

#[test]
fn taken_back_it_stays_whole_here_and_there_and_given_again_it_does_not_come_back_from_the_dead() {
    let room = Room::new();
    let (both, own) = (board(BOTH), board(OWN_ONLY));
    let of = json!({"task": room.task()});
    room.set(&both, json!({"key": "a", "value": 1, "sync": true}))
        .unwrap();
    room.set(
        &both,
        json!({"key": "b", "value": 2, "of": of, "sync": true}),
    )
    .unwrap();
    crate::plugins::kept::synced::turned(&held(&room.session), &both, &own).unwrap();
    assert_eq!(room.logged("own"), 2);
    assert_eq!(room.get(&own, json!({"key": "a"})), 1);
    assert_eq!(room.get(&own, json!({"key": "b", "of": of})), 2);
    room.set(&own, json!({"key": "a", "value": 9})).unwrap();
    assert_eq!(room.get(&own, json!({"key": "a"})), 9);

    crate::plugins::kept::synced::turned(&held(&room.session), &own, &both).unwrap();
    assert_eq!(room.get(&both, json!({"key": "a"})), 9);
    room.call(&both, Method::StoreDelete, json!({"key": "b", "of": of}))
        .unwrap();
    assert_eq!(room.get(&own, json!({"key": "b", "of": of})), Value::Null);
}

#[test]
fn each_limit_says_which_it_is() {
    let room = Room::new();
    let one = board(BOTH);
    let big = "x".repeat(17_000);
    let args = json!({"key": "big", "value": big, "sync": true});
    assert_eq!(why(room.set(&one, args)), Refused::TooBig);
    room.set(&one, json!({"key": "big", "value": big})).unwrap();

    let words = "x".repeat(16_000);
    let kept = |key: String, value: String| Op::OwnKept {
        d: OwnKept {
            whose: whose(&one),
            drawer: OWN.to_owned(),
            of: None,
            key,
            value: Some(json!(value)),
        },
    };
    let many = (0..65).map(|n| kept(format!("k{n}"), words.clone()));
    held(&room.session).commit_all(many.collect()).unwrap();
    let said = room
        .set(&one, json!({"key": "more", "value": words, "sync": true}))
        .unwrap_err();
    assert_eq!(
        (said.why, said.data),
        (Refused::Full, Some(json!({"kind": "full"})))
    );

    let again = (0..200).map(|n| kept("k0".to_owned(), format!("{n}{words}")));
    held(&room.session).commit_all(again.collect()).unwrap();
    let said = room
        .set(&one, json!({"key": "k0", "value": words, "sync": true}))
        .unwrap_err();
    let data = said.data.unwrap();
    assert_eq!((said.why, &data["kind"]), (Refused::Full, &json!("quota")));
    assert!(data["untilAt"].as_str().unwrap().ends_with("T00:00:00Z"));
}

#[test]
fn a_file_that_cannot_be_read_shuts_nothing_and_is_set_apart_as_it_was() {
    let room = Room::new();
    let one = board(BOTH);
    let of = json!({"task": room.task()});
    room.set(&one, json!({"key": "zoom", "value": 2})).unwrap();
    let at = crate::plugins::kept::own::aside(&room.private(), &one.id);
    std::fs::write(&at, "torn").unwrap();
    assert_eq!(room.get(&one, json!({"key": "zoom"})), 2);
    room.set(&one, json!({"key": "n", "value": 1, "of": of}))
        .unwrap();
    assert_eq!(room.get(&one, json!({"key": "n", "of": of})), 1);
    let unread = crate::plugins::kept::own::unread(&at);
    assert_eq!(std::fs::read(&unread).unwrap(), b"torn");
    crate::plugins::kept::own::forget(&room.private(), &one.id).unwrap();
    assert!(!at.exists() && !unread.exists());
}

#[test]
fn what_is_kept_here_after_it_was_synced_elsewhere_still_stands_once_both_are_seen() {
    let room = Room::new();
    let (both, own) = (board(BOTH), board(OWN_ONLY));
    room.set(&both, json!({"key": "zoom", "value": 1, "sync": true}))
        .unwrap();
    room.set(&own, json!({"key": "zoom", "value": 5})).unwrap();
    crate::plugins::kept::synced::turned(&held(&room.session), &own, &both).unwrap();
    assert_eq!(room.get(&both, json!({"key": "zoom"})), 5);
}

#[test]
fn a_version_tisty_brings_without_store_synced_leaves_a_copy_here() {
    let room = Room::new();
    let (both, own) = (board(BOTH), board(OWN_ONLY));
    room.set(&both, json!({"key": "a", "value": 1, "sync": true}))
        .unwrap();
    let cache = held(&room.session).paths.plugins();
    let records = cache.join(tisty_plugin::record::RECORDS);
    std::fs::create_dir_all(&records).unwrap();
    let said = serde_json::to_vec(&own).unwrap();
    std::fs::write(records.join("kanban-board.json"), said).unwrap();
    crate::plugins::kept::synced::settled(&held(&room.session), &[both], &cache);
    assert_eq!(room.get(&own, json!({"key": "a"})), 1);
}

#[test]
fn a_board_and_a_reader_that_share_nothing_use_it_as_it_is() {
    let room = Room::new();
    let board = plugin("team-board", &["store.synced", "tasks.read"]);
    let cards: Vec<Value> = (0..3).map(|_| json!({"task": room.task()})).collect();
    for (card, column) in cards.iter().zip(["todo", "doing", "todo"]) {
        room.set(
            &board,
            json!({"key": "column", "value": column, "of": card}),
        )
        .unwrap();
    }
    room.set(
        &board,
        json!({"key": "column", "value": "done", "of": cards[1]}),
    )
    .unwrap();
    let drawn = room.all(&board, json!({"key": "column"}));
    let columns: BTreeMap<String, &str> = drawn["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| (one["of"].to_string(), one["value"].as_str().unwrap()))
        .collect();
    let expected = cards.iter().map(Value::to_string);
    assert_eq!(columns, expected.zip(["todo", "done", "todo"]).collect());

    let reader = plugin("reading-place", &["store.own", "store.synced", "docs.read"]);
    let (_, book) = room.doc();
    let at = json!({"doc": book});
    room.set(&reader, json!({"key": "size", "value": 18}))
        .unwrap();
    for page in 1..=4 {
        room.set(&reader, json!({"key": "page", "value": page, "of": at}))
            .unwrap();
    }
    assert_eq!(room.logged_of(&reader), 0);
    room.set(
        &reader,
        json!({"key": "page", "value": 5, "of": at, "sync": true}),
    )
    .unwrap();
    assert_eq!(room.logged_of(&reader), 1);
    let kept = room.all(&reader, json!({}));
    let kept = kept["items"].as_array().unwrap();
    assert_eq!(kept.len(), 2);
    assert!(kept.contains(&json!({"key": "page", "of": at, "value": 5, "synced": true})));
    assert!(kept.contains(&json!({"key": "size", "of": null, "value": 18, "synced": false})));
}

#[test]
fn a_write_that_waited_while_the_plugin_was_removed_leaves_nothing() {
    let room = Room::new();
    let one = board(BOTH);
    let asked = std::cell::Cell::new(0);
    let removed_meanwhile = || {
        asked.set(asked.get() + 1);
        asked.get() > 1
    };
    let args = json!({"key": "a", "value": 1, "sync": true});
    let said = call_until(
        &room.session,
        &one,
        Method::StoreSet,
        &args,
        &removed_meanwhile,
    );
    assert_eq!(why(said), Refused::Cancelled);
    assert_eq!(room.logged("own"), 0);
}

#[test]
fn what_stands_here_over_the_others_is_taken_from_them_only_when_told_to() {
    let room = Room::new();
    let (both, own) = (board(BOTH), board(OWN_ONLY));
    room.set(&both, json!({"key": "zoom", "value": 1, "sync": true}))
        .unwrap();
    room.set(&own, json!({"key": "zoom", "value": 5})).unwrap();
    crate::plugins::kept::synced::turned(&held(&room.session), &own, &both).unwrap();
    room.set(&both, json!({"key": "zoom", "value": 6})).unwrap();
    assert_eq!(room.get(&both, json!({"key": "zoom"})), 6);
    assert_eq!(room.logged("own"), 1);
    room.set(&both, json!({"key": "zoom", "value": 7, "sync": false}))
        .unwrap();
    assert_eq!(room.get(&both, json!({"key": "zoom"})), 7);
    assert_eq!(room.logged("own"), 0);
}

#[test]
fn writing_another_name_does_not_make_an_old_one_the_last() {
    let room = Room::new();
    let (both, own) = (board(BOTH), board(OWN_ONLY));
    let far = |value: i32| {
        room.set(&both, json!({"key": "zoom", "value": value, "sync": true}))
            .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    let near = |key: &str, value: i32| {
        room.set(&own, json!({"key": key, "value": value})).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    far(1);
    near("zoom", 5);
    held(&room.session)
        .commit_last(vec![Op::OwnKept {
            d: OwnKept {
                whose: whose(&own),
                drawer: OWN.to_owned(),
                of: None,
                key: "zoom".to_owned(),
                value: Some(json!(9)),
            },
        }])
        .unwrap();
    near("theme", 2);
    crate::plugins::kept::synced::turned(&held(&room.session), &own, &both).unwrap();
    assert_eq!(room.get(&both, json!({"key": "zoom"})), 9);
    assert_eq!(room.get(&both, json!({"key": "theme"})), 2);
}

#[test]
fn a_name_let_go_leaves_no_copy_here() {
    let room = Room::new();
    let (both, own) = (board(BOTH), board(OWN_ONLY));
    room.set(&both, json!({"key": "zoom", "value": 1, "sync": true}))
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(5));
    room.set(&own, json!({"key": "zoom", "value": 5})).unwrap();
    crate::plugins::kept::synced::turned(&held(&room.session), &own, &both).unwrap();
    assert_eq!(room.get(&both, json!({"key": "zoom"})), 5);
    let gone = room.call(&both, Method::StoreDelete, json!({"key": "zoom"}));
    assert_eq!(gone.unwrap(), json!({"deleted": true}));
    for one in [&both, &own] {
        assert_eq!(room.get(one, json!({"key": "zoom"})), Value::Null);
    }
    crate::plugins::kept::synced::turned(&held(&room.session), &both, &own).unwrap();
    assert_eq!(room.get(&own, json!({"key": "zoom"})), Value::Null);
}

#[test]
fn a_script_goes_with_what_the_store_says_was_deleted_for_good_and_with_nothing_else() {
    use tisty_core::api::programs::scripts::{self, Manner, State as Stands, Wanted};
    let room = Room::new();
    let record = board(BOTH);
    let (task, folder) = (room.task(), room.folder());
    let ((doc, file), (free, _)) = (room.doc(), room.doc());
    let paths = held(&room.session).paths.clone();
    let home = paths.plugins();
    let hung = |name: &str, of: Value| {
        let of: Thing = serde_json::from_value(of).unwrap();
        let wanted = Wanted {
            owner: record.id.clone(),
            name: format!("{name}.sh"),
            script: "true".to_owned(),
            place: None,
            distro: None,
            seconds: 30,
            manner: Manner {
                of: Some(hung(&held(&room.session).state, &passing(&record), &of).unwrap()),
                ..Manner::default()
            },
        };
        scripts::approve(&home, &wanted, Timestamp::now()).unwrap();
    };
    hung("doc", json!({ "doc": file }));
    hung("folder", json!({ "folder": folder }));
    hung("task", json!({ "task": task }));
    let followed = || -> Vec<(String, bool)> {
        let state = tisty_core::cache::summarised(&paths.store(), paths.cache()).unwrap();
        scripts::follow(&home, &state);
        let all = scripts::standing(&home, &record.id).into_iter();
        all.map(|one| (one.name, one.state == Stands::Away))
            .collect()
    };
    let left = |all: &[(&str, bool)]| -> Vec<(String, bool)> {
        let named = |(name, away): &(&str, bool)| (format!("{name}.sh"), *away);
        all.iter().map(named).collect()
    };

    let all = left(&[("doc", false), ("folder", false), ("task", false)]);
    assert_eq!(followed(), all);
    let trash = |id| Op::DocTrash { id, with: None };
    room.commit(trash(free));
    assert_eq!(followed(), all);
    room.commit(trash(doc));
    let away = left(&[("doc", true), ("folder", false), ("task", false)]);
    assert_eq!(followed(), away);
    room.commit(Op::DocRestore { id: doc });
    assert_eq!(followed(), all);
    room.commit(Op::TaskDelete { id: task });
    room.commit(Op::FolderDelete { id: folder });
    room.commit(trash(doc));
    assert_eq!(followed(), left(&[("doc", true)]));
    let thrown = held(&room.session).state.trash[&doc].at;
    room.commit(Op::DocPurge { id: doc, thrown });
    assert_eq!(followed(), []);
}

#[test]
fn what_one_that_talked_sends_marks_whoever_reads_it_where_it_never_did() {
    let (here, there) = (Room::new(), Room::new());
    let both = plugin("board-that-talked", BOTH);
    let talks = |room: &Room| crate::plugins::kept::talked::talks(&room.private(), &both);
    let set = |value: &str| {
        here.set(&both, json!({"key": "said", "value": value, "sync": true}))
            .unwrap();
    };
    set("before");
    assert_eq!(here.logged_in(&both, "talked"), 0);

    crate::plugins::kept::talked::keep(&here.private(), &both.id).unwrap();
    set("what the agent said");
    assert_eq!(here.logged_in(&both, "talked"), 1);
    let ops = {
        let now = held(&here.session);
        tisty_core::store::read_all(now.paths.store()).unwrap()
    };
    let kept = ops
        .into_iter()
        .filter(|one| matches!(one.op, Op::OwnKept { .. }));
    held(&there.session)
        .commit_last(kept.map(|one| one.op).collect())
        .unwrap();

    let reads: [&dyn Fn(&Room); 3] = [
        &|room| drop(room.get(&both, json!({"key": "said"}))),
        &|room| drop(room.list(&both, json!({}))),
        &|room| drop(room.all(&both, json!({}))),
    ];
    for read in reads {
        for room in [&here, &there] {
            crate::plugins::kept::own::forget(&room.private(), &both.id).unwrap();
            assert!(!talks(room));
            read(room);
            assert!(talks(room));
        }
    }
}

#[test]
fn each_computer_marks_what_it_sends_though_another_did_before() {
    let room = Room::new();
    let both = plugin("board-of-two-computers", BOTH);
    crate::plugins::kept::talked::keep(&room.private(), &both.id).unwrap();
    let marks = || {
        let paths = held(&room.session).paths.clone();
        let all = tisty_core::store::read_all(paths.store()).unwrap();
        let of = |op: &Op| matches!(op, Op::OwnKept { d } if d.drawer == "talked");
        all.iter().filter(|one| of(&one.op)).count()
    };
    let set = |value: i32| {
        room.set(&both, json!({"key": "said", "value": value, "sync": true}))
            .unwrap();
    };
    room.commit(Op::OwnKept {
        d: OwnKept {
            whose: whose(&both),
            drawer: "talked".to_owned(),
            of: None,
            key: "talked".to_owned(),
            value: Some(json!("another computer")),
        },
    });
    set(1);
    assert_eq!(marks(), 2);
    set(2);
    assert_eq!(marks(), 2);
}

#[test]
fn what_one_that_talked_sent_keeps_its_mark_once_it_may_no_longer_send() {
    let room = Room::new();
    let (both, own) = (
        plugin("board-sent-once", BOTH),
        plugin("board-sent-once", OWN_ONLY),
    );
    crate::plugins::kept::talked::keep(&room.private(), &both.id).unwrap();
    room.set(&both, json!({"key": "said", "value": 1, "sync": true}))
        .unwrap();
    crate::plugins::kept::own::forget(&room.private(), &both.id).unwrap();

    crate::plugins::kept::synced::turned(&held(&room.session), &both, &own).unwrap();

    assert_eq!(room.get(&own, json!({"key": "said"})), 1);
    assert!(crate::plugins::kept::talked::talks(&room.private(), &own));
}

#[test]
fn a_plugin_made_for_the_first_minor_keeps_only_what_is_its_own() {
    let room = Room::new();
    let first = Installed {
        api: "1.0.0".to_owned(),
        ..board(&["store.own"])
    };
    let of = json!({ "kind": "task", "id": Ulid::generate().to_string() });
    for (method, args, named) in [
        (Method::StoreGet, json!({ "key": "a", "of": of }), "of"),
        (Method::StoreDelete, json!({ "key": "a", "of": of }), "of"),
        (Method::StoreList, json!({ "of": of }), "of"),
        (Method::StoreList, json!({ "synced": true }), "synced"),
        (
            Method::StoreSet,
            json!({ "key": "a", "value": 1, "of": of }),
            "of",
        ),
        (
            Method::StoreSet,
            json!({ "key": "a", "value": 1, "sync": false }),
            "sync",
        ),
    ] {
        let said = room.call(&first, method, args.clone());
        assert_eq!(said, Err(Fault::invalid(named)), "{method:?} {args}");
    }
    room.set(&first, json!({ "key": "a", "value": 1 })).unwrap();
    assert_eq!(room.get(&first, json!({ "key": "a" })), json!(1));
}
