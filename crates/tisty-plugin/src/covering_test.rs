use std::collections::BTreeMap;

use super::*;
use crate::family;
use crate::package::Package;
use crate::permission::{Narrowing, all, rule_of};
use crate::trust::Provenance;
use crate::update::{Update, update};
use crate::{Admission, admit};

fn asks(id: &str, more: &str) -> String {
    format!(r#"{{"id":"{id}","why":"It needs it.","required":false{more}}}"#)
}

fn package(version: &str, api: &str, permissions: &[String]) -> Admission {
    let manifest = format!(
        r#"{{"id":"kanban-board","name":"Kanban","version":"{version}","api":"{api}","description":"A board.","author":{{"name":"Ana","url":"https://example.com"}},"repository":"https://example.com/kanban","license":"MIT","tisty":">=1.0.0","platforms":["windows","macos","linux"],"permissions":[{}],"contributes":{{}}}}"#,
        permissions.join(",")
    );
    let files = BTreeMap::from([
        ("manifest.json".to_owned(), manifest.into_bytes()),
        ("app.js".to_owned(), b"x".to_vec()),
    ]);
    admit(
        &Package::from_contents(files).unwrap(),
        Provenance::Reviewed,
    )
    .unwrap()
}

fn before(given: &[&str], refused: &[&str]) -> Installed {
    let all: Vec<String> = given.iter().chain(refused).map(|id| asks(id, "")).collect();
    let admission = package("1.0.0", "1.0.0", &all);
    let taken: Vec<Grant> = admission
        .optional()
        .map(Grant::of)
        .filter(|one| given.contains(&one.id.as_str()))
        .collect();
    crate::install::choose_each(&admission, &taken, &taken, &[]).unwrap()
}

/// What it holds after, and what is asked of the person.
fn after(was: &Installed, api: &str, permissions: &[String]) -> (Vec<String>, Vec<String>) {
    let ids = |all: &[Grant]| all.iter().map(|one| one.id.clone()).collect();
    match update(was, &package("2.0.0", api, permissions)).unwrap() {
        Update::Ready(record) => (ids(&record.granted), Vec::new()),
        Update::Paused(paused) => (ids(&paused.record.granted), ids(&paused.asks)),
    }
}

fn one(id: &str) -> Vec<String> {
    vec![id.to_owned()]
}

fn grant(id: &str, required: bool, reach: Reach) -> Grant {
    Grant {
        id: id.to_owned(),
        required,
        reach,
        within: None,
    }
}

fn to_next(was: &Installed, asked: &Grant) -> Answered {
    answered(was, &Version::new(1, 1, 0), asked)
}

#[test]
fn what_an_older_permission_gave_is_given_and_what_was_refused_stays_refused() {
    for covering in COVERINGS {
        let held = covering.in_agents.iter().map(|id| (id, true));
        for (id, held) in held.chain(covering.whole.iter().map(|id| (id, false))) {
            let reach = match held {
                false => Reach::Everything,
                true => Reach::Root(Root::Agents),
            };
            let asked = grant(id, false, reach);
            let gave = to_next(&before(&[covering.was], &[]), &asked);
            assert_eq!(gave, Answered::Given, "{} to {id}", covering.was);
            let refused = to_next(&before(&[], &[covering.was]), &asked);
            assert_eq!(refused, Answered::Refused, "{} to {id}", covering.was);
        }
    }
}

#[test]
fn who_answered_what_waited_among_agents_is_never_let_see_what_waits_everywhere() {
    let was = before(&["agents.resolve"], &[]);
    let everywhere = grant("reviews.read", false, Reach::Everything);
    assert_eq!(to_next(&was, &everywhere), Answered::Never);
    let there = grant("reviews.read", false, Reach::Root(Root::Agents));
    assert_eq!(to_next(&was, &there), Answered::Given);
}

#[test]
fn who_saw_the_copies_of_agents_goes_on_seeing_them_unasked_and_sees_no_others() {
    let there = grant("history.read", false, Reach::Root(Root::Agents));
    let everywhere = grant("history.read", false, Reach::Everything);
    let asks_there = [asks("history.read", r#","root":"agents""#)];
    let gave =
        |was: &Installed, asked: &[String]| match update(was, &package("2.0.0", "1.1.0", asked))
            .unwrap()
        {
            Update::Ready(record) => (record.granted, Vec::new()),
            Update::Paused(paused) => (paused.record.granted, paused.asks),
        };

    let saw = before(&["agents.resolve"], &[]);
    assert_eq!(gave(&saw, &asks_there), (vec![there.clone()], vec![]));
    let all = [asks("history.read", "")];
    assert_eq!(gave(&saw, &all), (vec![], vec![everywhere]));

    let only_listed = before(&["agents.read", "agents.write"], &[]);
    assert_eq!(gave(&only_listed, &asks_there), (vec![], vec![there]));
    let refused = before(&["agents.read"], &["agents.resolve"]);
    assert_eq!(gave(&refused, &asks_there), (vec![], vec![]));
}

#[test]
fn one_it_now_needs_and_was_refused_is_asked_for() {
    let was = before(&[], &["agents.import"]);
    let needed = grant("files.read", true, Reach::Everything);
    assert_eq!(to_next(&was, &needed), Answered::Never);
}

#[test]
fn who_refused_to_bring_files_may_settle_a_change_and_still_has_none_read() {
    let was = before(&["agents.resolve"], &["agents.import"]);
    for required in [false, true] {
        let comes = grant("mirror.in", required, Reach::Root(Root::Agents));
        assert_eq!(to_next(&was, &comes), Answered::Given);
    }
    let read = |required| to_next(&was, &grant("files.read", required, Reach::Everything));
    assert_eq!(read(false), Answered::Refused);
    assert_eq!(read(true), Answered::Never);
}

#[test]
fn writing_to_the_files_lets_nothing_come_from_them() {
    let was = before(&["agents.write"], &["agents.resolve", "agents.import"]);
    let agents = Reach::Root(Root::Agents);
    for (id, reach) in [("mirror.in", agents), ("files.read", Reach::Everything)] {
        let asked = grant(id, false, reach);
        assert_eq!(to_next(&was, &asked), Answered::Refused, "{id}");
    }
}

#[test]
fn no_mirror_names_a_file_it_does_not_keep_without_files_read() {
    for name in ["mirror.set", "mirror.list"] {
        let door = family::door(name).unwrap();
        assert!(door.may.contains(&"files.read"), "{name}");
        assert!(!door.any.contains(&"files.read"), "{name}");
    }
}

#[test]
fn nothing_comes_in_before_the_person_is_asked() {
    assert_eq!(family::door("mirror.set").unwrap().does, family::Does::Asks);
}

#[test]
fn nothing_is_given_past_the_folder_the_older_one_was_held_to() {
    let was = before(&["agents.write", "agents.resolve", "agents.import"], &[]);
    for id in ["docs.add", "docs.organize", "mirror.out", "mirror.in"] {
        for reach in [Reach::Everything, Reach::Folder("Trips".to_owned())] {
            assert_eq!(to_next(&was, &grant(id, false, reach)), Answered::Never);
        }
    }
}

#[test]
fn what_happened_is_told_of_agents_alone_to_who_read_them() {
    let was = before(&["agents.read"], &[]);
    let asked = |reach| to_next(&was, &grant("activity.read", false, reach));
    assert_eq!(asked(Reach::Root(Root::Agents)), Answered::Given);
    assert_eq!(asked(Reach::Everything), Answered::Never);
}

#[test]
fn it_holds_once_as_a_plugin_goes_from_the_first_minor_to_the_next() {
    let asked = grant("mirror.out", false, Reach::Root(Root::Agents));
    let mut was = before(&["agents.write"], &[]);
    let still = answered(&was, &Version::new(1, 0, 0), &asked);
    assert_eq!(still, Answered::Never);
    was.api = "1.1.0".to_owned();
    assert_eq!(to_next(&was, &asked), Answered::Never);
}

#[test]
fn nobody_is_given_what_no_older_one_gave() {
    let every: Vec<&str> = COVERINGS.iter().map(|one| one.was).collect();
    let was = before(&every, &[]);
    let covered = |id: &str| {
        COVERINGS
            .iter()
            .any(|one| one.in_agents.contains(&id) || one.whole.contains(&id))
    };
    let delicate = [
        "secrets.pass",
        "sends.confirmed",
        "talks.open",
        "talks.send",
    ];
    assert!(!delicate.into_iter().any(covered));
    for id in all().map(|rule| rule.id).filter(|id| !covered(id)) {
        let asked = grant(id, false, Reach::Everything);
        assert_eq!(to_next(&was, &asked), Answered::Never, "{id}");
    }
}

#[test]
fn an_update_goes_on_with_no_question_over_what_was_already_given() {
    let was = before(&["agents.read"], &[]);
    let next = [asks("store.own", "")];
    assert_eq!(after(&was, "1.1.0", &next), (one("store.own"), vec![]));
    assert_eq!(after(&was, "1.0.0", &next), (vec![], one("store.own")));
}

#[test]
fn running_programs_is_asked_for_whatever_it_did_with_hooks() {
    let was = before(&["agents.hooks"], &[]);
    let now = after(&was, "1.1.0", &[asks("processes.run", "")]);
    assert_eq!(now, (vec![], one("processes.run")));
}

#[test]
fn a_permission_that_was_there_already_is_never_turned_on_by_another() {
    let was = before(&["agents.read"], &["store.own"]);
    let now = after(&was, "1.1.0", &[asks("store.own", "")]);
    assert_eq!(now, (vec![], vec![]));
}

/// One given over all of Tisty with no question, and why that is no more than the person had given.
struct Whole {
    id: &'static str,
    why: &'static str,
    /// The calls that still have to prove it: whoever answers the first one proves it, or it leaves the table.
    proved_by: &'static [&'static str],
}

const PLACES: &str = "Without a place it reaches nothing. Each place was chosen by the person for that use, or comes from \
    those Tisty used: only what they allowed and used on that computer, in sight in Settings, where once taken away it \
    never returns, and given on one computer it is worth nothing on another, not even with the book copied.";

const GIVEN_WHOLE: &[Whole] = &[
    Whole {
        id: "store.own",
        why: "It holds only what the plugin itself keeps.",
        proved_by: &[],
    },
    Whole {
        id: "mirror.obeyed",
        why: PLACES,
        proved_by: &[],
    },
    Whole {
        id: "mirror.runnable",
        why: PLACES,
        proved_by: &[],
    },
    Whole {
        id: "files.read",
        why: PLACES,
        proved_by: &[],
    },
    Whole {
        id: "processes.keep",
        why: "It approves no script: each is shown whole and waits for a yes, and once more when it changes.",
        proved_by: &[],
    },
    Whole {
        id: "files.attached",
        why: "It reaches the files links.getFile and links.getPreview already told of, and never all they hold: nothing \
            of a document it may not read, and nothing of a task to who only had links.read.",
        proved_by: &[],
    },
];

#[test]
fn what_is_given_with_no_question_is_held_to_a_folder_or_says_why_not() {
    let mut whole = Vec::new();
    for covering in COVERINGS {
        for id in covering.in_agents.iter().chain(covering.whole) {
            let asked = grant(id, false, Reach::Everything);
            if to_next(&before(&[covering.was], &[]), &asked) == Answered::Given {
                whole.push(*id);
            }
        }
    }
    let said: Vec<&str> = GIVEN_WHOLE.iter().map(|one| one.id).collect();
    let unsaid: Vec<&&str> = whole.iter().filter(|id| !said.contains(id)).collect();
    assert!(unsaid.is_empty(), "given whole with no reason: {unsaid:?}");
    let stale: Vec<&&str> = said.iter().filter(|id| !whole.contains(id)).collect();
    assert!(stale.is_empty(), "no longer given whole: {stale:?}");
}

#[test]
fn a_reason_nobody_could_prove_yet_is_proved_with_the_first_call_that_can() {
    for one in GIVEN_WHOLE {
        for name in one.proved_by {
            let door = family::door(name).unwrap_or_else(|| panic!("{name} is no call"));
            assert!(
                !door.ready,
                "{name} answers now, so a test has to prove this of {}, and then it leaves proved_by: {}",
                one.id, one.why
            );
        }
    }
}

/// Those that come with more risk than the one they were given with. Each has its reason in `GIVEN_WHOLE`.
const RISKIER: &[(&str, &str)] = &[
    ("agents.write", "mirror.obeyed"),
    ("agents.hooks", "mirror.runnable"),
    ("agents.import", "mirror.in"),
    ("agents.import", "files.read"),
    ("links.read", "files.attached"),
];

#[test]
fn a_yes_never_grows_into_a_riskier_one_but_for_those_agreed() {
    let mut grown = Vec::new();
    for covering in COVERINGS {
        let was = rule_of(covering.was).unwrap().class;
        for id in covering.in_agents.iter().chain(covering.whole) {
            let now = rule_of(id).unwrap();
            if now.class > was || now.optional_only {
                grown.push((covering.was, *id));
            }
        }
    }
    assert_eq!(grown, RISKIER);
}

#[test]
fn going_back_a_minor_never_brings_back_what_the_person_took_away() {
    let was = before(&["agents.read"], &[]);
    let both = [asks("agents.read", ""), asks("store.own", "")];
    let step = |was: &Installed, version: &str, api: &str, all: &[String]| match update(
        was,
        &package(version, api, all),
    )
    .unwrap()
    {
        Update::Ready(record) => (record, Vec::new()),
        Update::Paused(paused) => (paused.record, paused.asks),
    };
    let (mut next, asked) = step(&was, "2.0.0", "1.1.0", &both);
    assert!(asked.is_empty() && next.granted.iter().any(|one| one.id == "store.own"));
    next.granted.retain(|one| one.id != "store.own");

    let (still, _) = step(&next, "3.0.0", "1.1.0", &both);
    assert!(!still.granted.iter().any(|one| one.id == "store.own"));

    let (back, asked) = step(&next, "3.0.0", "1.0.0", &both[..1]);
    assert!(asked.is_empty());
    let (again, asked) = step(&back, "4.0.0", "1.1.0", &both);
    let given = again.granted.iter().any(|one| one.id == "store.own");
    assert!(!given, "given back with no question; asked: {asked:?}");
}

#[test]
fn what_is_held_to_the_agents_folder_may_be_asked_for_there() {
    let next = ["history.read", "history.restore"];
    for id in COVERINGS.iter().flat_map(|one| one.in_agents) {
        let folder = rule_of(id).unwrap().narrowing == Narrowing::OptionalFolder;
        assert!(folder || next.contains(id), "{id}");
    }
}
