use std::cell::{Cell, RefCell};

use super::*;

fn key(window: &str, plugin: &str, watch: &str) -> Key {
    Key {
        window: window.to_owned(),
        plugin: plugin.to_owned(),
        watch: watch.to_owned(),
    }
}

fn watch(grows: bool) -> Watch {
    Watch {
        method: Method::TasksList,
        args: json!({}),
        grows,
        heard: Mutex::default(),
    }
}

fn holding(granted: &[&str]) -> Installed {
    let held: Vec<Value> = granted
        .iter()
        .map(|id| json!({ "id": id, "required": false, "reach": "everything" }))
        .collect();
    let record = json!({
        "id": "kanban-board", "name": "Kanban", "version": "1.0.0", "api": "1.0.0",
        "print": "abc", "provenance": "loose", "declared": held, "granted": held,
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}

fn refused(record: &Installed, method: &str, args: Value) -> Fault {
    watch_of(record, method, args).map(|_| ()).unwrap_err()
}

fn same() -> impl Fn() -> Arc<State> {
    let state = Arc::new(State::default());
    move || Arc::clone(&state)
}

#[test]
fn only_what_the_plugin_may_read_is_watched() {
    let record = holding(&["tasks.read", "network.fetch", "processes.run"]);
    for name in [
        "network.fetch",
        "processes.run",
        "live.watch",
        "ui.copy",
        "no.such",
    ] {
        assert_eq!(
            refused(&record, name, json!({})).why,
            Refused::Unfit,
            "{name}"
        );
    }
    for name in [
        "docs.list",
        "docs.draw",
        "links.getNetwork",
        "store.get",
        "settings.get",
    ] {
        let why = refused(&record, name, json!({})).why;
        assert_eq!(why, Refused::Denied, "{name}");
    }
    let (_, wakes) = watch_of(&record, "tasks.list", Value::Null).unwrap();
    assert_eq!(wakes, ["tasks", "docs"]);
}

#[test]
fn it_comes_whole_so_no_page_of_it_is_asked_for() {
    let record = holding(&["tasks.read"]);
    let after = json!({ "after": "01JH2Z8Q4W3N7RV5KX0M9TCDEF" });
    assert_eq!(refused(&record, "tasks.list", after).why, Refused::Invalid);
    assert!(watch_of(&record, "tasks.list", json!({ "after": null })).is_ok());
    assert_eq!(
        refused(&record, "tasks.list", json!([])).why,
        Refused::Invalid
    );
    let long = json!({ "list": "x".repeat(LONGEST_ARGS) });
    assert_eq!(refused(&record, "tasks.list", long).why, Refused::TooBig);
}

#[test]
fn with_nobody_left_watching_nothing_is_wanted() {
    let watches = Watches::default();
    assert!(!watches.any());
    watches.begin(key("main", "a", "1"), watch(false)).unwrap();
    watches.begin(key("doc", "a", "1"), watch(false)).unwrap();
    let again = watches.begin(key("main", "a", "1"), watch(false));
    assert_eq!(again, Err(Refused::Invalid));
    watches.forget("doc");
    assert!(watches.any());
    watches.end(|one| *one == key("main", "a", "1"));
    assert!(!watches.any());
}

#[test]
fn a_plugin_that_watches_too_much_leaves_room_to_the_others() {
    let watches = Watches::default();
    for nth in 0..MOST_OF_A_PLUGIN {
        let one = key("main", "a", &nth.to_string());
        watches.begin(one, watch(false)).unwrap();
    }
    let full = watches.begin(key("doc", "a", "more"), watch(false));
    assert_eq!(full, Err(Refused::Full));
    assert!(watches.begin(key("main", "b", "1"), watch(false)).is_ok());
}

#[test]
fn what_was_already_heard_is_not_told_again() {
    let kept = watch(false);
    let said = json!({ "items": [1, 2], "next": null });
    let first = kept.news(said.clone(), false).unwrap();
    assert_eq!((first.kind, &first.value), (LiveKind::Whole, &said));
    assert_eq!(kept.news(said.clone(), false), None);
    assert!(kept.news(said, true).is_some());
    let other = kept
        .news(json!({ "items": [1], "next": null }), false)
        .unwrap();
    assert_eq!(other.value["items"], json!([1]));
}

#[test]
fn of_what_only_grows_comes_what_is_new_or_was_said_anew() {
    let kept = watch(true);
    kept.news(json!({ "state": "working", "items": ["a", "b"] }), false);
    let more = kept
        .news(json!({ "state": "idle", "items": ["a", "B", "c"] }), false)
        .unwrap();
    assert_eq!(more.kind, LiveKind::More);
    assert_eq!(more.value, json!({ "state": "idle", "items": ["B", "c"] }));
    let shorter = kept.news(json!({ "state": "idle", "items": ["a"] }), false);
    assert_eq!(shorter.unwrap().kind, LiveKind::Whole);
    let afresh = kept.news(json!({ "state": "idle", "items": ["a", "b"] }), true);
    assert_eq!(afresh.unwrap().kind, LiveKind::Whole);
}

#[test]
fn a_reach_that_changed_meanwhile_ends_it_only_when_it_may_no_longer_be_read() {
    let method = Method::TasksList;
    assert_eq!(cut_off(None, method), Refused::Stopped);
    let less = holding(&["docs.read"]);
    assert!(matches!(cut_off(Some(&less), method), Refused::Lacks(_)));
    assert_eq!(
        cut_off(Some(&holding(&["tasks.read"])), method),
        Refused::Busy
    );
}

#[test]
fn every_page_comes_as_one() {
    let one = |_: Method, args: &Value| {
        Ok(match args["after"].as_str() {
            None => json!({ "items": [1, 2], "next": "2", "veiled": 1 }),
            Some("2") => json!({ "items": [3], "next": "3", "veiled": 2 }),
            _ => json!({ "items": [4], "next": null, "veiled": 0 }),
        })
    };
    let said = whole(Method::TasksList, &json!({}), &one, &same()).unwrap();
    assert_eq!(
        said,
        json!({ "items": [1, 2, 3, 4], "next": null, "veiled": 3 })
    );
}

#[test]
fn pages_of_two_moments_are_never_put_together() {
    let moved = Cell::new(0);
    let one = |_: Method, args: &Value| {
        moved.set(moved.get() + 1);
        Ok(match args["after"].is_null() {
            true => json!({ "items": [moved.get()], "next": "1" }),
            false => json!({ "items": [moved.get()], "next": null }),
        })
    };
    let still = Arc::new(State::default());
    let states = RefCell::new(vec![Arc::clone(&still), still]);
    let now = || states.borrow_mut().pop().unwrap_or_default();
    let said = whole(Method::TasksList, &json!({}), &one, &now);
    assert_eq!(said.unwrap()["items"], json!([1, 2]));
    let never = || Arc::new(State::default());
    let said = whole(Method::TasksList, &json!({}), &one, &never);
    assert_eq!(said.unwrap_err().why, Refused::Busy);
}

#[test]
fn a_page_that_leads_to_itself_ends() {
    let one = |_: Method, _: &Value| Ok(json!({ "items": [1], "next": "1" }));
    let said = whole(Method::TasksList, &json!({}), &one, &same());
    assert_eq!(said.unwrap_err().why, Refused::Failed);
}

#[test]
fn what_is_too_long_is_said_so_before_it_is_all_held() {
    let page = "x".repeat(1_000_000);
    let asked = Cell::new(0);
    let one = |_: Method, _: &Value| {
        asked.set(asked.get() + 1);
        Ok(json!({ "items": [page], "next": asked.get().to_string() }))
    };
    let said = whole(Method::TasksList, &json!({}), &one, &same());
    assert_eq!(said.unwrap_err().why, Refused::TooBig);
    assert!(asked.get() <= LONGEST_WHOLE / page.len() + 1);
}

#[test]
fn a_long_document_comes_whole_with_the_print_of_all_of_it() {
    let words = ["uno ", "dos"];
    let one = |method: Method, args: &Value| {
        Ok(match (method, args["after"].is_null()) {
            (Method::DocsListEntries, _) => json!({ "print": print_of_text("uno dos") }),
            (_, true) => {
                json!({ "body": { "text": words[0], "cut": true }, "next": "4", "print": null })
            }
            _ => json!({ "body": { "text": words[1], "cut": false }, "next": null, "print": null }),
        })
    };
    let said = whole(Method::DocsGet, &json!({ "id": "x" }), &one, &same()).unwrap();
    assert_eq!(said["body"], json!({ "text": "uno dos", "cut": false }));
    assert_eq!(said["print"], json!(print_of_text("uno dos")));
}

#[test]
fn what_is_drawn_is_what_the_document_says_now() {
    let drawn = RefCell::new(Vec::new());
    let one = |method: Method, args: &Value| {
        Ok(match method {
            Method::DocsListEntries => json!({ "print": "now" }),
            _ => {
                drawn.borrow_mut().push(args["print"].clone());
                json!({ "items": [], "next": null })
            }
        })
    };
    let args = json!({ "id": "x", "print": "long ago" });
    whole(Method::DocsDraw, &args, &one, &same()).unwrap();
    assert_eq!(drawn.into_inner(), [json!("now")]);
}

#[test]
fn whoever_watches_hears_of_the_links_read_after_a_save_and_no_more() {
    let watches = Watches::default();
    watches.owes_links("nobody");
    watches.begin(key("main", "a", "1"), watch(false)).unwrap();
    watches.begin(key("main", "b", "1"), watch(false)).unwrap();
    watches.end(|one| one.plugin == "b");
    assert_eq!(watches.links_owed(), ["a"]);
    assert_eq!(watches.links_owed(), ["a"]);
    assert!(watches.links_owed().is_empty());
    watches.owes_links("a");
    assert_eq!(watches.links_owed(), ["a"]);
}

#[test]
fn what_a_type_of_document_lets_out_reaches_every_plugin_that_watches() {
    let was = State::default();
    let mut now = State::default();
    assert!(!plugin_events::types_judged((&was, &now)));
    let kind = "recipe".to_owned();
    now.policies.kinds.insert(kind, Default::default());
    assert!(plugin_events::types_judged((&was, &now)));
}

#[test]
fn what_a_plugin_keeps_on_every_computer_moves_for_it_alone_wherever_it_was_written() {
    use tisty_core::event::{DeviceId, Event, Op, OwnKept};
    let record = holding(&[]);
    let kept = |was: &State, whose, drawer: &str, value| {
        let d = OwnKept {
            whose,
            drawer: drawer.to_owned(),
            of: None,
            key: "zoom".to_owned(),
            value,
        };
        let from = DeviceId("another_one".to_owned());
        let mut now = was.clone();
        now.apply(&Event::new(from, jiff::Timestamp::now(), Op::OwnKept { d }));
        now
    };
    let before = State::default();
    assert!(!kept_moved((&before, &before), &record));
    let after = kept(&before, whose(&record), OWN, Some(json!(1)));
    assert!(kept_moved((&before, &after), &record));
    let changed = kept(&after, whose(&record), OWN, Some(json!(2)));
    assert!(kept_moved((&after, &changed), &record));
    let gone = kept(&changed, whose(&record), OWN, None);
    assert!(kept_moved((&changed, &gone), &record));

    let mut other = whose(&record);
    other.plugin = "another".to_owned();
    for (theirs, drawer) in [(other, OWN), (whose(&record), "tisty")] {
        let now = kept(&after, theirs, drawer, Some(json!(1)));
        assert_ne!(now.plugin_data, after.plugin_data);
        assert!(!kept_moved((&after, &now), &record), "{drawer}");
    }
}

#[test]
fn what_agents_ask_for_moves_when_it_comes_and_when_it_is_settled() {
    use tisty_core::event::DeviceId;
    use tisty_core::model::{DocId, Proposed};
    let none = State::default();
    let mut asked = none.clone();
    let proposed = Proposed {
        body: "# Rule".to_owned(),
        print: "abc".to_owned(),
        base: None,
        at: jiff::Timestamp::UNIX_EPOCH,
        by: DeviceId("another_one".to_owned()),
        via: None,
    };
    asked.proposals.insert(DocId::generate(), proposed);
    assert!(!waits_moved((&none, &none)));
    assert!(!waits_moved((&asked, &asked)));
    assert!(waits_moved((&none, &asked)));
    assert!(waits_moved((&asked, &none)));

    let mut drafted = none.clone();
    let draft = json!({
        "made": {
            "kind": "rule", "name": "tone", "whom": "me", "computer": "another_one", "files": [],
        },
        "print": "abc", "at": "2026-12-30T10:00:00Z", "by": "another_one",
    });
    let draft = serde_json::from_value(draft).unwrap();
    drafted.drafts.insert(DocId::generate(), draft);
    assert!(waits_moved((&none, &drafted)));
    assert!(waits_moved((&drafted, &none)));
}

#[test]
fn a_written_document_is_told_to_who_reads_its_past_without_reading_documents() {
    use tisty_core::event::{DeviceId, DocAdd, Event, Op};
    use tisty_core::model::{DocId, FolderId};
    let id = DocId::generate();
    let added = Op::DocAdd {
        id,
        d: DocAdd {
            file: "2026-12-30-sheet.md".to_owned(),
            ..DocAdd::default()
        },
    };
    let empty = State::default();
    let mut now = empty.clone();
    let from = DeviceId("another_one".to_owned());
    now.apply(&Event::new(from, jiff::Timestamp::now(), added));
    let nothing = Written::default();
    let mut doc = Written::default();
    doc.docs.insert(id);
    let mut folder = Written::default();
    folder.folders.insert(FolderId::generate());

    for permission in [history::READ, reviews::READ] {
        let record = holding(&[permission]);
        let moved = |written, states| papers_moved(&record, permission, written, states);
        assert!(moved(&doc, (&now, &now)), "{permission}");
        assert!(moved(&doc, (&empty, &now)), "{permission}");
        assert!(moved(&doc, (&now, &empty)), "{permission}");
        assert!(moved(&folder, (&now, &now)), "{permission}");
        assert!(!moved(&doc, (&empty, &empty)), "{permission}");
        assert!(!moved(&nothing, (&now, &now)), "{permission}");
        assert!(!papers_moved(
            &holding(&["docs.read"]),
            permission,
            &doc,
            (&now, &now)
        ));
    }
}

#[test]
fn what_no_event_says_wakes_only_what_is_made_with_it() {
    let drawn = |day, diagrams: Option<&str>, languages: Value| {
        Some(Around {
            day: jiff::civil::date(2026, 12, day),
            sync: None,
            diagrams: diagrams.map(str::to_owned),
            drawers: serde_json::from_value(json!({ "languages": languages })).unwrap(),
        })
    };
    let around = |day, diagrams| drawn(day, diagrams, json!({}));
    let mut seen = Surroundings::default();
    assert!(seen.moved(None).is_empty());
    assert_eq!(seen.moved(around(1, None)), [TASKS, DOCS, SYNC]);
    assert!(seen.moved(around(1, None)).is_empty());
    assert_eq!(seen.moved(around(1, Some("diagrams"))), [DOCS]);
    assert_eq!(seen.moved(around(2, Some("diagrams"))), [TASKS, DOCS]);
    let tables = || drawn(2, Some("diagrams"), json!({ "csv": "tables" }));
    assert_eq!(seen.moved(tables()), [DOCS]);
    assert!(seen.moved(tables()).is_empty());
    assert_eq!(seen.moved(around(2, Some("diagrams"))), [DOCS]);
}

#[test]
fn what_is_watched_is_never_told_as_pressed_and_always_waits_as_the_read_it_is() {
    let args = json!({ "of": { "doc": "x" } });
    for name in ["tasks.list", "docs.draw", "store.getAll", "history.list"] {
        let method = Method::named(name).unwrap();
        let (asked, with, hand) = by_itself(method, &args);
        assert_eq!((asked, with, hand), (method, &args, None), "{name}");
        assert!(patience(method).is_some(), "{name}");
    }
}

#[test]
fn the_versions_of_a_file_outside_are_not_watched_and_those_of_a_document_are() {
    let who = holding(&["history.read", "files.read"]);
    let file = json!({ "of": { "place": "notes", "file": "a.txt" } });
    assert_eq!(refused(&who, "history.list", file).why, Refused::Unfit);
    let doc = json!({ "of": { "doc": "4nnctnme-0354" } });
    assert!(watch_of(&who, "history.list", doc).is_ok());
}

#[test]
fn a_plugin_of_the_next_api_holding_nothing_watches_its_places_and_is_told_as_they_move() {
    let record = json!({
        "id": "kanban-board", "name": "Kanban", "version": "1.0.0", "api": "1.1.0",
        "print": "abc", "provenance": "loose", "declared": [], "granted": [],
    });
    let who = Installed::read(record.to_string().as_bytes()).unwrap();
    for name in ["live.watch", "live.drop"] {
        let door = tisty_plugin::family::door(name).unwrap();
        assert!(lacks::person(&who, Method::Next(door)).is_none(), "{name}");
    }

    let (watch, wakes) = watch_of(&who, "places.list", Value::Null).unwrap();
    assert_eq!(wakes, ["places", "tasks", "docs"]);
    let watches = Watches::default();
    let mine = key("main", "kanban-board", "places");
    watches.begin(mine.clone(), watch).unwrap();
    let kept = watches.kept(&mine).unwrap();

    let none = json!({ "items": [], "next": null });
    let one = json!({ "items": [{ "id": "notes" }], "next": null });
    assert_eq!(kept.news(none.clone(), true).unwrap().value, none);
    assert_eq!(kept.news(none, false), None);
    assert_eq!(kept.news(one.clone(), false).unwrap().value, one);

    watches.end(|key| *key == mine);
    assert!(!watches.any());
}
