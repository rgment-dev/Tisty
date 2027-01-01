use std::collections::BTreeMap;
#[cfg(tisty_flag = "plugin_api_next")]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(tisty_flag = "plugin_api_next")]
use std::time::{Duration, Instant};

use serde_json::json;
use tisty_plugin::bridge::METHODS;
use tisty_plugin::calls::{Ask, By, Lacks};
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_plugin::manifest::Reach;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_plugin::record::Grant;
use tisty_plugin::trust::Provenance;

use super::*;
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::asking::sends::{Leaving, To, Word};

// Which ones talked is known to the whole process, so each test has its own.
fn board(id: &str) -> Installed {
    Installed {
        id: id.to_owned(),
        name: "Weather".to_owned(),
        version: "1.0.0".to_owned(),
        api: "1.0.0".to_owned(),
        print: "abc".to_owned(),
        provenance: Provenance::Reviewed,
        sealed_by: None,
        declared: Vec::new(),
        granted: Vec::new(),
        guides: BTreeMap::new(),
        linked: Vec::new(),
        stated: tisty_plugin::runs::Stated::default(),
    }
}

#[test]
fn only_a_plugin_that_talked_is_held_back() {
    let private = tempfile::tempdir().unwrap();
    assert_eq!(asks(private.path(), &board("it-never-talked")), Ok(false));

    crate::plugins::kept::talked::keep(private.path(), "another-that-talked").unwrap();
    assert_eq!(asks(private.path(), &board("it-never-talked")), Ok(false));
}

#[test]
fn one_that_talked_and_may_not_ask_sends_nothing() {
    let private = tempfile::tempdir().unwrap();
    crate::plugins::kept::talked::keep(private.path(), "it-may-not-ask").unwrap();
    let lacks = Refused::Lacks(Lacks {
        by: By::Person,
        permission: CONFIRMED,
        ask: Ask::Never,
    });
    assert_eq!(asks(private.path(), &board("it-may-not-ask")), Err(lacks));
}

#[test]
fn a_no_is_told_as_one() {
    assert_eq!(allowed::<()>(Answered::Declined).unwrap_err().why, NO);
}

// Each call says here whether it writes inside Tisty, so one that comes later is not let out unasked by an oversight.
const STAYS: &[&str] = &[
    "agents.openImport",
    "agents.setMeterMark",
    "docs.addEntry",
    "docs.append",
    "docs.create",
    "docs.deleteEntry",
    "docs.moveEntry",
    "docs.unflag",
    "docs.update",
    "docs.updateEntry",
    "linked.ask",
    "notices.show",
    "store.delete",
    "store.set",
    "tasks.addNote",
    "tasks.create",
    "tree.show",
    "ui.setItems",
];

#[test]
fn every_call_that_does_more_than_read_says_whether_it_leaves_tisty() {
    let reads = |name: &str| {
        let does = name.split_once('.').map_or(name, |(_, does)| does);
        ["get", "list", "check", "search", "draw", "plan"]
            .iter()
            .any(|one| does.starts_with(one))
    };
    for (name, method) in METHODS {
        let leaves = method.exit().goes_beyond() || *method == Method::NetworkFetch;
        let told = [reads(name), STAYS.contains(name), leaves];
        let times = told.iter().filter(|one| **one).count();
        assert_eq!(times, 1, "{name}: {told:?}");
    }
}

#[cfg(tisty_flag = "plugin_api_next")]
const NEXT_STAYS: &[&str] = &[
    "clock.set",
    "device.record",
    "docs.createFolder",
    "docs.move",
    "docs.removeEntries",
    "docs.setFields",
    "drafts.drop",
    "drafts.hold",
    "drafts.save",
    "files.add",
    "files.forgetAside",
    "files.read",
    "history.compare",
    "history.get",
    "history.keep",
    "history.restore",
    "live.drop",
    "network.askSite",
    "places.ask",
    "processes.drop",
    "reviews.drop",
    "reviews.open",
    "reviews.propose",
    "talks.check",
    "talks.close",
    "talks.fill",
    "talks.handOff",
    "talks.open",
    "talks.send",
    "talks.set",
    "talks.stop",
    "tasks.close",
    "tasks.update",
    "texts.openLink",
];

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn every_call_of_the_next_minor_says_whether_it_leaves_tisty_too() {
    use tisty_plugin::family::{Does, doors};
    let does_more = |does| matches!(does, Does::Writes | Does::Asks);
    let untold: Vec<_> = doors()
        .filter(|door| does_more(door.does))
        .filter(|door| NEXT_STAYS.contains(&door.name) == door.exit.goes_beyond())
        .map(|door| door.name)
        .collect();
    assert!(untold.is_empty(), "{untold:?}");
}

#[test]
fn only_the_window_is_told_that_it_is_asked_elsewhere() {
    let looked = || json!({"ticket": "T"});
    assert_eq!(marked(looked(), false), looked());
    assert_eq!(
        marked(looked(), true),
        json!({"ticket": "T", "askedApart": true})
    );
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn one_that_talked_makes_no_mirror_write_what_the_person_is_not_shown() {
    let board = board("it-keeps-a-mirror");
    for (name, shown) in [
        ("mirror.run", false),
        ("mirror.pause", false),
        ("mirror.set", true),
        ("mirror.drop", true),
    ] {
        let exit = tisty_plugin::family::door(name).unwrap().exit;
        assert!(exit.goes_beyond(), "{name}");
        assert_eq!(unseen_or_not(&board, exit, true).is_ok(), shown, "{name}");
        assert_eq!(unseen_or_not(&board, exit, false), Ok(()), "{name}");
    }
}

#[test]
fn what_sends_is_the_network_and_all_that_goes_beyond_tisty() {
    assert!(Method::NetworkFetch.exit().sends());
    assert!(!Method::NetworkFetch.exit().goes_beyond());
    for (name, method) in METHODS {
        let leaves = method.exit().goes_beyond() || *method == Method::NetworkFetch;
        assert_eq!(method.exit().sends(), leaves, "{name}");
    }
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn a_call_of_the_next_minor_sends_when_it_goes_beyond_tisty() {
    let next = |name| Method::Next(tisty_plugin::family::door(name).unwrap());
    for name in [
        "mirror.set",
        "mirror.run",
        "mirror.pause",
        "mirror.drop",
        "network.signIn",
        "processes.keep",
    ] {
        assert!(next(name).exit().sends(), "{name}");
    }
    for name in ["history.keep", "texts.openLink", "network.askSite"] {
        assert!(!next(name).exit().sends(), "{name}");
    }
}

#[test]
fn only_one_that_talked_and_may_not_ask_is_told_what_it_lacks() {
    let private = tempfile::tempdir().unwrap();
    assert_eq!(
        lacking(
            private.path(),
            &board("it-lacks-nothing"),
            Method::NetworkFetch
        ),
        None
    );

    crate::plugins::kept::talked::keep(private.path(), "it-lacks-the-sends").unwrap();
    assert_eq!(
        lacking(
            private.path(),
            &board("it-lacks-the-sends"),
            Method::NetworkFetch
        ),
        Some(Lacks {
            by: By::Person,
            permission: CONFIRMED,
            ask: Ask::Never,
        })
    );
}

#[cfg(tisty_flag = "plugin_api_next")]
fn confirmed() -> Grant {
    Grant {
        id: CONFIRMED.to_owned(),
        required: false,
        reach: Reach::Everything,
        within: None,
    }
}

#[cfg(tisty_flag = "plugin_api_next")]
fn declaring(id: &str) -> Installed {
    Installed {
        api: "1.1.0".to_owned(),
        declared: vec![confirmed()],
        ..board(id)
    }
}

#[cfg(tisty_flag = "plugin_api_next")]
fn let_to_send(id: &str) -> Installed {
    tisty_plugin::update::allow(declaring(id), &confirmed(), true).unwrap()
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn one_that_talked_sends_only_while_the_person_lets_it_ask() {
    let private = tempfile::tempdir().unwrap();
    let id = "it-is-let-and-then-not";
    crate::plugins::kept::talked::keep(private.path(), id).unwrap();
    let off = Lacks {
        by: By::Person,
        permission: CONFIRMED,
        ask: Ask::Settings,
    };
    let held_back = || {
        let record = declaring(id);
        assert_eq!(asks(private.path(), &record), Err(Refused::Lacks(off)));
        assert_eq!(
            lacking(private.path(), &record, Method::NetworkFetch),
            Some(off)
        );
    };

    held_back();

    let mut record = let_to_send(id);
    assert_eq!(asks(private.path(), &record), Ok(true));
    assert_eq!(lacking(private.path(), &record, Method::NetworkFetch), None);

    record.granted.clear();
    assert_eq!(record, declaring(id));
    held_back();
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn what_writes_outside_unseen_stays_shut_to_one_that_talked() {
    let private = tempfile::tempdir().unwrap();
    let id = "it-would-write-unseen";
    for method in [Method::AgentsRunSync, Method::AgentsSetSync] {
        assert_eq!(let_go(private.path(), &let_to_send(id), method), Ok(false));
    }
    crate::plugins::kept::talked::keep(private.path(), id).unwrap();
    let record = let_to_send(id);
    for method in [Method::AgentsRunSync, Method::AgentsSetSync] {
        let lacks = lacking(private.path(), &record, method).unwrap();
        assert_eq!((lacks.permission, lacks.ask), (CONFIRMED, Ask::Never));
        assert!(let_go(private.path(), &record, method).is_err());
    }
    assert_eq!(
        let_go(private.path(), &record, Method::AgentsKeep),
        Ok(true)
    );
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn a_mirror_that_would_write_unseen_is_told_what_it_lacks_before_it_is_called() {
    let private = tempfile::tempdir().unwrap();
    let id = "it-asks-what-its-mirror-lacks";
    crate::plugins::kept::talked::keep(private.path(), id).unwrap();
    let named = |name| Method::Next(tisty_plugin::family::door(name).unwrap());
    let record = let_to_send(id);
    for name in ["mirror.run", "mirror.pause"] {
        let lacks = lacking(private.path(), &record, named(name)).unwrap();
        assert_eq!((lacks.permission, lacks.ask), (CONFIRMED, Ask::Never));
        assert_eq!(
            let_go(private.path(), &record, named(name)),
            Err(Refused::Lacks(lacks))
        );
    }
    let set = named("mirror.set");
    assert!(lacking(private.path(), &declaring(id), set).is_some());
    assert_eq!(lacking(private.path(), &record, set), None);
}

#[cfg(tisty_flag = "plugin_api_next")]
struct Note;

#[cfg(tisty_flag = "plugin_api_next")]
impl Leaves for Note {
    fn leaving(&self) -> Leaving {
        Leaving {
            to: To::browser(&url::Url::parse("https://example.com/in").unwrap()),
            items: Vec::new(),
            with_key: None,
        }
    }
}

#[cfg(tisty_flag = "plugin_api_next")]
fn sent_on(word: Word, id: &str) -> Result<Yes<Note>, Fault> {
    let private = tempfile::tempdir().unwrap();
    crate::plugins::kept::talked::keep(private.path(), id).unwrap();
    let record = let_to_send(id);
    let asked = asks(private.path(), &record).unwrap();
    let door = Door::default();
    let stop = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let call = scope.spawn(|| {
            let heard = Heard {
                tell: &|| (),
                stopped: &|| stop.load(Ordering::SeqCst),
            };
            door.out(crate::plugins::kept::who::who(&record), asked, Note, heard)
        });
        let began = Instant::now();
        let shown = loop {
            if let Some(shown) = door.now() {
                break shown;
            }
            let waits = !call.is_finished() && began.elapsed() < Duration::from_secs(60);
            if !waits {
                stop.store(true, Ordering::SeqCst);
                panic!("no question");
            }
            std::thread::sleep(Duration::from_millis(2));
        };
        let answered = door.answer(&shown.ticket, word);
        if !answered {
            stop.store(true, Ordering::SeqCst);
        }
        assert!(answered);
        allowed(call.join().unwrap()?)
    })
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn what_one_that_talked_and_is_let_to_send_leaves_only_on_the_yes() {
    assert!(sent_on(Word::Yes, "it-sends-on-a-yes").is_ok());
    let refused = sent_on(Word::No, "it-stays-on-a-no").err().unwrap();
    assert_eq!(refused.why, NO);
}
