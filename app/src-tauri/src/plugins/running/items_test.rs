use tisty_core::Op;
use tisty_core::event::{DeviceId, DocAdd, Event, FolderAdd, ListAdd, TaskAdd};
use tisty_plugin::manifest::Reach;
use ulid::Ulid;

use super::*;
use crate::plugins::calls::ui::items::tests::{ALL, given, grant, holding};

fn apply(state: &mut State, op: Op) {
    let when = "2026-12-01T00:00:00Z".parse().unwrap();
    state.apply(&Event::new(DeviceId("dev_a".into()), when, op));
}

fn folder(state: &mut State) -> Ulid {
    let id = Ulid::generate();
    let d = FolderAdd {
        name: "Work".into(),
        order: "a0".into(),
        parent: None,
        icon: None,
        color: None,
        computer: None,
    };
    apply(state, Op::FolderAdd { id, d });
    id
}

fn doc(state: &mut State, file: &str, folder: Option<Ulid>) -> Ulid {
    let id = Ulid::generate();
    let d = DocAdd {
        file: file.to_owned(),
        order: "a0".into(),
        folder,
        ..DocAdd::default()
    };
    apply(state, Op::DocAdd { id, d });
    id
}

fn who(said: Option<Seen>) -> Vec<String> {
    said.unwrap_or_default().by.into_keys().collect()
}

#[test]
fn a_menu_on_a_document_tells_only_the_plugins_that_may_read_it() {
    let mut state = State::default();
    let work = folder(&mut state);
    let inside = doc(&mut state, "pc-1", Some(work));
    doc(&mut state, "pc-2", None);
    let all = [
        given("everywhere", &["docs.read"]),
        given("locked-too", &["docs.read", "docs.locked"]),
        holding(
            "one-folder",
            vec![grant("docs.read", Reach::Folder(work.to_string()))],
        ),
        given("none", &ALL),
    ];

    let first = seen(&state, &all, Bar::Doc, "pc-1").unwrap();
    assert_eq!((first.locked, first.archived), (false, false));
    assert_eq!(first.by["everywhere"].as_deref(), Some("doc"));
    assert_eq!(who(Some(first)), ["everywhere", "locked-too", "one-folder"]);
    assert_eq!(
        who(seen(&state, &all, Bar::Doc, "pc-2")),
        ["everywhere", "locked-too"]
    );
    assert_eq!(seen(&state, &all, Bar::Doc, &inside.to_string()), None);

    apply(&mut state, Op::DocLock { id: inside });
    let shut = seen(&state, &all, Bar::Doc, "pc-1").unwrap();
    assert!(shut.locked);
    assert_eq!(who(Some(shut)), ["locked-too"]);
}

#[test]
fn a_menu_on_a_task_a_list_or_a_folder_tells_only_those_that_reach_it() {
    let mut state = State::default();
    let (list, task) = (Ulid::generate(), Ulid::generate());
    let d = ListAdd {
        name: "Home".into(),
        order: "a0".into(),
        color: None,
    };
    apply(&mut state, Op::ListAdd { id: list, d });
    let d = TaskAdd {
        list: Some(list),
        ..TaskAdd::new("Water the plants", "a0")
    };
    apply(&mut state, Op::TaskAdd { id: task, d });
    let work = folder(&mut state);
    let all = [
        given("docs", &["docs.read"]),
        given("tasks", &["tasks.read"]),
        holding(
            "other-list",
            vec![grant("tasks.read", Reach::List("other".to_owned()))],
        ),
        holding(
            "this-list",
            vec![grant("tasks.read", Reach::List(list.to_string()))],
        ),
    ];

    let of = |state: &State, at, id: Ulid| seen(state, &all, at, &id.to_string());
    assert_eq!(who(of(&state, Bar::Task, task)), ["tasks", "this-list"]);
    assert_eq!(who(of(&state, Bar::List, list)), ["tasks", "this-list"]);
    assert_eq!(who(of(&state, Bar::Folder, work)), ["docs"]);
    assert_eq!(of(&state, Bar::View, work), None);
    assert_eq!(of(&state, Bar::Folder, list), None);

    apply(&mut state, Op::ListArchive { id: list });
    assert!(of(&state, Bar::List, list).unwrap().archived);
}
