use serde_json::{Value, json};
use tisty_plugin::settings::{Kind, Setting};

use super::*;
use crate::plugins::door::pass::testing::{pass, stands_without};
use crate::plugins::kept::settings::{held_for, set};

fn granted(permissions: &[(&str, Option<&str>)]) -> Installed {
    let granted: Vec<Value> = permissions
        .iter()
        .map(|(id, within)| {
            json!({"id": id, "required": false, "reach": "everything", "within": within})
        })
        .collect();
    serde_json::from_value(json!({
        "id": "kanban", "name": "Kanban", "version": "1.0.0", "api": "1.0.0", "print": "abc",
        "provenance": "reviewed", "declared": granted, "granted": granted,
    }))
    .unwrap()
}

#[test]
fn a_list_is_one_the_plugin_reads_or_writes_tasks_in_while_it_is_there() {
    use tisty_core::Op;
    use tisty_core::event::{DeviceId, Event, ListAdd};
    use ulid::Ulid;

    let mut state = State::default();
    let mut happens = |op: Op| {
        let at = jiff::Timestamp::from_millisecond(1).unwrap();
        state.apply(&Event::new(DeviceId("dev_a".into()), at, op));
    };
    let [work, home, old] = [(); 3].map(|()| {
        let id = Ulid::generate();
        let d = ListAdd {
            name: "Una".into(),
            order: "a0".into(),
            color: None,
        };
        happens(Op::ListAdd { id, d });
        id
    });
    happens(Op::ListArchive { id: old });

    let reached = |permissions: &[(&str, Option<&str>)]| {
        let mut lists = lists_of(&state, &granted(permissions));
        lists.sort();
        lists
    };
    let sorted = |all: &[Ulid]| {
        let mut all: Vec<String> = all.iter().map(Ulid::to_string).collect();
        all.sort();
        all
    };
    let (at_work, at_home) = (work.to_string(), home.to_string());
    assert_eq!(reached(&[("docs.read", None)]), Vec::<String>::new());
    assert_eq!(reached(&[("tasks.read", None)]), sorted(&[work, home]));
    assert_eq!(reached(&[("tasks.write", None)]), sorted(&[work, home]));
    let narrowed = [("tasks.read", Some(at_work.as_str()))];
    assert_eq!(reached(&narrowed), sorted(&[work]));
    assert_eq!(
        reached(&[narrowed[0], ("tasks.write", Some(at_home.as_str()))]),
        sorted(&[work, home])
    );

    let private = tempfile::tempdir().unwrap();
    let into = vec![Setting {
        id: "into".to_owned(),
        title: "Make the tasks in".to_owned(),
        hint: None,
        kind: Kind::List,
    }];
    let named = |permissions: &[(&str, Option<&str>)]| Named {
        folders: Vec::new(),
        lists: reached(permissions),
    };
    let keep = |named: &Named, id: Ulid| {
        let said = json!(id.to_string());
        set(private.path(), "kanban", &into, named, "into", said)
    };
    let everywhere = named(&[("tasks.read", None)]);
    assert!(keep(&everywhere, old).is_err());
    assert_eq!(keep(&everywhere, home).unwrap()["into"], json!(at_home));
    let later = held_for(private.path(), "kanban", &into, &named(&narrowed));
    assert_eq!(later["into"], Value::Null);
}

#[test]
fn reading_its_settings_ends_with_what_told_it_of_a_list_and_with_nothing_else() {
    use tisty_core::Op;
    use tisty_core::event::{DeviceId, Event, ListAdd};

    let list = ulid::Ulid::generate();
    let mut state = State::default();
    let d = ListAdd {
        name: "Una".into(),
        order: "a0".into(),
        color: None,
    };
    let happens = jiff::Timestamp::from_millisecond(1).unwrap();
    let op = Op::ListAdd { id: list, d };
    state.apply(&Event::new(DeviceId("dev_a".into()), happens, op));
    let (reads, writes, docs) = ("tasks.read", "tasks.write", "docs.read");
    let told = |permissions: &[&str]| {
        let all: Vec<_> = permissions.iter().map(|one| (*one, None)).collect();
        let pass = pass(&granted(&all), "settings.get");
        let named = named_to(&state, &pass);
        (pass, named.lists)
    };

    let (one, lists) = told(&[PERMISSION, reads, docs]);
    assert_eq!(lists, [list.to_string()]);
    assert!(!stands_without(&one, PERMISSION));
    assert!(!stands_without(&one, reads));
    assert!(stands_without(&one, docs));

    let (both, _) = told(&[PERMISSION, reads, writes]);
    assert!(stands_without(&both, reads) && stands_without(&both, writes));

    let (none, lists) = told(&[PERMISSION, docs]);
    assert!(lists.is_empty() && stands_without(&none, docs));
}
