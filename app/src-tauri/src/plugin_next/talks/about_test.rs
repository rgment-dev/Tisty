use serde_json::json;
use tisty_core::Op;
use tisty_core::event::{DocAdd, FolderAdd, Said, TaskAdd};
use ulid::Ulid;

use super::*;
use crate::housed::Housed;
use crate::{Paths, Session};

fn who(granted: &serde_json::Value) -> Installed {
    let record = json!({
        "id": "talker", "name": "Talker", "version": "1.0.0", "api": "1.1.0",
        "print": "abc", "provenance": "reviewed", "declared": granted, "granted": granted,
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}

fn all_of(ids: &[&str]) -> Installed {
    let held: Vec<_> = ids
        .iter()
        .map(|id| json!({ "id": id, "required": false, "reach": "everything" }))
        .collect();
    who(&json!(held))
}

fn why(state: &State, record: &Installed, thing: &Thing) -> Refused {
    told(state, record, thing).unwrap_err().why
}

#[test]
fn it_is_told_by_its_title_only_to_who_may_read_it() {
    let mut session = Housed::new(|at| {
        let paths = Paths::new(at.join("data"), at.join("config"));
        std::fs::create_dir_all(paths.docs()).unwrap();
        Session::at(paths).unwrap()
    });
    let [task, doc, folder, other] = std::array::from_fn(|_| Ulid::generate());
    let one = |name: &str| FolderAdd {
        name: name.into(),
        order: "a0".into(),
        parent: None,
        icon: None,
        color: None,
        computer: None,
    };
    let page = DocAdd {
        file: "page-1".into(),
        order: "a0".into(),
        said: Some(Said::of("# Payments\n")),
        folder: Some(folder),
        ..DocAdd::default()
    };
    let d = TaskAdd {
        title: "Check the card".into(),
        ..TaskAdd::default()
    };
    for op in [
        Op::FolderAdd {
            id: folder,
            d: one("Shop"),
        },
        Op::FolderAdd {
            id: other,
            d: one("Home"),
        },
        Op::DocAdd { id: doc, d: page },
        Op::TaskAdd { id: task, d },
    ] {
        session.commit(op).unwrap();
    }
    let state = &session.state;
    let thing = |said: serde_json::Value| -> Thing { serde_json::from_value(said).unwrap() };
    let named = |said: &Thing, record: &Installed| {
        told(state, record, said)
            .map(|one| (one.kind, one.title))
            .unwrap()
    };
    let [task, doc, folder, other] = [
        thing(json!({ "task": task })),
        thing(json!({ "doc": "page-1" })),
        thing(json!({ "folder": folder })),
        thing(json!({ "folder": other })),
    ];

    let both = all_of(&["tasks.read", "docs.read"]);
    assert_eq!(named(&task, &both), (Kind::Task, "Check the card".into()));
    assert_eq!(named(&doc, &both), (Kind::Doc, "Payments".into()));
    assert_eq!(named(&folder, &both), (Kind::Folder, "Shop".into()));

    let only_tasks = all_of(&["tasks.read"]);
    assert_eq!(why(state, &only_tasks, &doc), Refused::Missing);
    assert_eq!(why(state, &only_tasks, &folder), Refused::Missing);
    let only_docs = all_of(&["docs.read"]);
    assert_eq!(why(state, &only_docs, &task), Refused::Missing);
    let Thing::Folder { folder: at } = &folder else {
        unreachable!()
    };
    let narrowed = who(&json!([
        { "id": "docs.read", "required": false, "reach": { "folder": at.to_string() } }
    ]));
    assert_eq!(named(&doc, &narrowed), (Kind::Doc, "Payments".into()));
    assert_eq!(why(state, &narrowed, &other), Refused::Missing);

    let gone = thing(json!({ "task": Ulid::generate() }));
    assert_eq!(why(state, &both, &gone), Refused::Missing);
    let words = thing(json!({ "text": "of nothing" }));
    assert_eq!(why(state, &both, &words), Refused::Invalid);
}
