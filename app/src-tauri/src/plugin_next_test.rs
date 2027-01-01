use tisty_plugin::bridge::Method;
use tisty_plugin::family::{Does, doors};

use super::*;
use crate::plugin_bridge::lacks;
use crate::plugins::kept::approved::Approved;

#[test]
fn every_call_tisty_answers_has_a_file_that_answers_it_and_one_it_only_tells_has_none_to() {
    for door in doors().filter(|one| one.does != Does::Hears) {
        let answered = passed(door.name).is_some() || answers(door.name).is_some();
        assert!(answered, "{}", door.name);
    }
    assert!(answers("tasks.list").is_none());
    assert!(answers("tasks").is_none());
}

/// Answered by the window, which alone knows when a page is gone.
const IN_THE_WINDOW: &[&str] = &["live"];

#[test]
fn a_call_said_to_be_answered_is_not_left_to_a_file_with_nothing_in_it() {
    let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let table = std::fs::read_to_string(here.join("plugin_next.rs")).unwrap();
    // Each arm says what it takes and ends in the file that answers it.
    let arms: Vec<(&str, &str)> = table
        .split("::answer")
        .filter_map(|arm| arm.rsplit_once("=> "))
        .collect();
    let file_of = |name: &str| {
        let takes = |said: &str| {
            let said = format!("\"{said}\"");
            let mut arms = arms.iter();
            arms.find_map(|(taken, file)| taken.contains(&said).then_some(*file))
        };
        takes(name).or_else(|| takes(name.split('.').next()?))
    };
    for door in doors().filter(|one| one.ready && one.does != Does::Hears) {
        let file = file_of(door.name).unwrap_or_else(|| panic!("{} goes to no file", door.name));
        let file = file.trim_start_matches("calls::");
        let under = file.replace("::", "/");
        let own = [format!("{under}/answer.rs"), format!("{under}.rs")];
        let own = own.map(|one| here.join("plugins/calls").join(one));
        let at = own
            .into_iter()
            .find(|one| one.exists())
            .unwrap_or_else(|| here.join(format!("plugin_next/{file}.rs")));
        let said = std::fs::read_to_string(at).unwrap();
        let empty = said.contains("fn answer(_: &");
        assert!(
            !empty || IN_THE_WINDOW.contains(&file),
            "{} is said to be answered, and {file}.rs answers nothing",
            door.name
        );
    }
}

/// They ask, and what is written after is not theirs to count.
const ONLY_ASKS: &[&str] = &[
    "files.read",
    "history.compare",
    "history.get",
    "places.ask",
    "reviews.open",
    "texts.openLink",
];

/// They write once the person says yes, each in the file that counts it.
const COUNTS_FROM_THE_YES: &[(&str, &str)] = &[
    ("device.record", "plugins/calls/device/recording"),
    ("files.forgetAside", "plugins/asking/aside"),
    ("files.putBack", "plugins/asking/aside"),
    ("files.setAside", "plugins/asking/aside"),
    ("history.restore", "plugins/calls/history/returned"),
    ("mirror.drop", "plugin_next/mirror/undoing"),
    ("mirror.set", "plugin_next/mirror/setting"),
    ("network.askSite", "plugins/asking/site"),
    ("network.signIn", "plugins/asking/sign_in"),
    ("processes.keep", "plugins/asking/scripts"),
];

#[test]
fn whatever_asks_and_then_writes_counts_it_from_the_yes() {
    let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for door in doors().filter(|one| one.ready && one.does == Does::Asks) {
        let mut counts = COUNTS_FROM_THE_YES.iter();
        let Some((_, file)) = counts.find(|(name, _)| *name == door.name) else {
            assert!(
                ONLY_ASKS.contains(&door.name),
                "{} asks and nobody said whether it writes: closing Tisty does not wait for it, so hold UNFINISHED.after() \
                 from the yes and name it in COUNTS_FROM_THE_YES, or name it in ONLY_ASKS",
                door.name
            );
            continue;
        };
        let said = std::fs::read_to_string(here.join(format!("{file}.rs"))).unwrap();
        // Held where the yes comes in, or handed from there to who writes.
        let held = said.contains("UNFINISHED") && said.contains(".after()");
        assert!(held, "{}", door.name);
    }
}

/// What also changes with no call that writes it, and is said to have moved where it does.
const MOVED_APART: &[&str] = &[
    tisty_plugin::watching::FILES,
    tisty_plugin::watching::HISTORY,
    tisty_plugin::watching::PLACES,
    tisty_plugin::watching::PROCESSES,
    tisty_plugin::watching::REVIEWS,
    tisty_plugin::watching::STORE,
    CLOCK,
    DRAFTS,
    TASKS,
    WORDS,
];

#[test]
fn whatever_may_be_watched_has_who_says_that_it_changed() {
    use tisty_plugin::watching::watched;
    let written: Vec<_> = doors().filter(|one| one.ready).filter_map(moves).collect();
    for door in doors().filter(|one| one.ready) {
        let Some(how) = watched(Method::Next(door)) else {
            continue;
        };
        let area = how.wakes[0];
        assert!(
            written.contains(&area) || MOVED_APART.contains(&area),
            "{} may be watched and nobody says when it changes: say live::moved where it does and name it in MOVED_APART, \
             or mark it outside if Tisty cannot know",
            door.name
        );
    }
}

#[test]
fn only_what_writes_says_by_itself_that_something_changed() {
    let door = |name| tisty_plugin::family::door(name).unwrap();
    assert_eq!(moves(door("history.keep")), Some("history"));
    for name in [
        "tasks.update",
        "docs.move",
        "drafts.hold",
        "history.list",
        "history.restore",
        "live.changed",
    ] {
        assert_eq!(moves(door(name)), None, "{name}");
    }
}

#[test]
fn leaving_waits_for_what_writes_and_never_for_what_is_only_read() {
    let door = |name| tisty_plugin::family::door(name).unwrap();
    for name in [
        "files.list",
        "files.read",
        "history.get",
        "history.compare",
        "history.restore",
    ] {
        assert!(!holds_leaving(door(name)), "{name}");
    }
    for name in ["files.add", "docs.move", "tasks.update", "history.keep"] {
        assert!(holds_leaving(door(name)), "{name}");
    }
}

#[test]
fn a_record_that_says_a_waiting_permission_was_given_opens_nothing() {
    use tisty_plugin::permission::{TABLE, all};
    for one in all().skip(TABLE.len()).map(|one| one.id) {
        let held = tisty_plugin::bridge::holds(&holding(&[one]), one);
        assert_eq!(held, tisty_plugin::bridge::served(one), "{one}");
    }
}

fn holding(granted: &[&str]) -> Installed {
    let held: Vec<Value> = granted
        .iter()
        .map(|id| serde_json::json!({ "id": id, "required": false, "reach": "everything" }))
        .collect();
    let record = serde_json::json!({
        "id": "kanban-board", "name": "Kanban", "version": "1.0.0", "api": "1.1.0",
        "print": "abc", "provenance": "reviewed", "declared": held, "granted": held,
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}

#[test]
fn each_call_is_shut_to_a_plugin_that_holds_every_permission_but_those_that_open_it() {
    let every: Vec<&str> = tisty_plugin::permission::all().map(|one| one.id).collect();
    for door in doors().filter(|one| one.does != Does::Hears) {
        let others: Vec<&str> = every
            .iter()
            .copied()
            .filter(|id| !door.any.contains(id))
            .collect();
        let shut = lacks::person(&holding(&others), Method::Next(door));
        assert_eq!(shut.is_none(), door.any.is_empty(), "{}", door.name);
        for id in door.any {
            let open = lacks::person(&holding(&[id]), Method::Next(door));
            let given = tisty_plugin::bridge::served(id);
            assert_eq!(
                open.is_none(),
                given || door.any.is_empty(),
                "{} with {id}",
                door.name
            );
        }
    }
}

#[test]
fn a_call_ends_when_anything_it_may_lean_on_is_taken_back() {
    let compare = tisty_plugin::family::door("history.compare").unwrap();
    let approved = Approved::default();
    let record = holding(&["docs.read", "tasks.read"]);
    assert!(approved.open(record.clone()));
    let stands = || approved.stands(&record, Method::Next(compare));
    assert!(stands());

    approved.renew(holding(&[
        "docs.read",
        "tasks.read",
        "store.own",
        "links.read",
    ]));
    assert!(stands());

    approved.renew(holding(&["tasks.read"]));
    assert!(!stands());
}
