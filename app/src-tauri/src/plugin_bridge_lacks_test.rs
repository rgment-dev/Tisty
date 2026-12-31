use std::collections::BTreeMap;

use serde_json::json;
use tisty_plugin::calls::Fault;
use tisty_plugin::manifest::Reach;
use tisty_plugin::record::Grant;
use tisty_plugin::trust::Provenance;

use super::*;
use crate::plugins::kept::os_folders::testing::{bases, letting, untouched};
use crate::plugins::kept::why::{because, failed, told as told_as, told_out};

const NOTES: &str = "{home}/Documents/notes/**";
const SKILLS: &str = "{home}/.claude/skills/**";

fn grant(id: &str) -> Grant {
    Grant {
        id: id.to_owned(),
        required: false,
        reach: Reach::Everything,
        within: None,
    }
}

fn record(declared: &[&str], granted: &[&str], linked: &[&str]) -> Installed {
    Installed {
        id: "kanban-board".to_owned(),
        name: "Kanban".to_owned(),
        version: "1.0.0".to_owned(),
        api: "1.0.0".to_owned(),
        print: "abc".to_owned(),
        provenance: Provenance::Reviewed,
        sealed_by: None,
        declared: declared.iter().map(|one| grant(one)).collect(),
        granted: granted.iter().map(|one| grant(one)).collect(),
        guides: BTreeMap::new(),
        linked: linked.iter().map(|one| (*one).to_owned()).collect(),
        stated: Default::default(),
    }
}

fn system(ask: Ask) -> Lacks {
    Lacks::system(ask)
}

#[test]
fn a_refusal_with_nothing_lacking_reaches_the_window_as_its_number_and_word_alone() {
    for (why, code, word) in [
        (Refused::Denied, 1, "denied"),
        (Refused::Busy, 2, "busy"),
        (Refused::TooBig, 9, "too-big"),
    ] {
        assert_eq!(
            serde_json::to_value(Fault::from(why)).unwrap(),
            json!({ "code": code, "message": word })
        );
    }
}

#[test]
fn what_is_lacking_goes_in_the_data_of_the_refusal() {
    let told = |lacks| serde_json::to_value(Fault::from(Refused::Lacks(lacks))).unwrap();
    assert_eq!(
        told(system(Ask::Now)),
        json!({
            "code": 14,
            "message": "barred",
            "data": { "lacks": { "by": "system", "permission": "folders", "ask": "now" } },
        })
    );
    let off = person(&record(&["linked.read"], &[], &[]), Method::LinkedGet).unwrap();
    assert_eq!(
        told(off),
        json!({
            "code": 1,
            "message": "denied",
            "data": { "lacks": { "by": "person", "permission": "linked.read", "ask": "settings" } },
        })
    );
    let none = nowhere_on(Method::PlatformListWsl, Os::Macos).unwrap();
    assert_eq!(
        told(none),
        json!({
            "code": 15,
            "message": "absent",
            "data": { "lacks": { "by": "nowhere", "permission": "platform.wsl", "ask": "never" } },
        })
    );
}

#[test]
fn a_permission_turned_off_is_in_settings_and_one_never_asked_for_is_not() {
    let off = record(&["tasks.read"], &[], &[]);
    assert_eq!(
        person(&off, Method::TasksList).map(|one| one.ask),
        Some(Ask::Settings)
    );
    assert_eq!(
        person(&off, Method::DocsList).map(|one| one.ask),
        Some(Ask::Never)
    );
}

#[test]
fn a_granted_permission_lacks_nothing_whatever_its_reach() {
    let mut narrow = record(&["tasks.read"], &["tasks.read"], &[]);
    narrow.granted[0].reach = Reach::List("one".to_owned());
    assert_eq!(person(&narrow, Method::TasksGet), None);
}

#[test]
fn any_linked_permission_opens_the_ask_for_files() {
    let reads = record(&["linked.read"], &["linked.read"], &[]);
    assert_eq!(person(&reads, Method::LinkedAsk), None);
    let off = record(&["linked.read"], &[], &[]);
    assert_eq!(
        person(&off, Method::LinkedAsk).map(|one| one.ask),
        Some(Ask::Settings)
    );
}

#[test]
fn reading_documents_lacks_nothing_with_a_private_type_and_names_it_when_only_that_is_off() {
    let given = record(&["docs.private"], &["docs.private"], &[]);
    assert_eq!(person(&given, Method::DocsGet), None);

    let off = person(&record(&["docs.private"], &[], &[]), Method::DocsGet).unwrap();
    assert_eq!((off.permission, off.ask), ("docs.private", Ask::Settings));
    let both = person(
        &record(&["docs.read", "docs.private"], &[], &[]),
        Method::DocsGet,
    )
    .unwrap();
    assert_eq!((both.permission, both.ask), ("docs.read", Ask::Settings));
}

#[test]
fn wsl_is_there_on_windows_alone() {
    assert_eq!(nowhere_on(Method::PlatformListWsl, Os::Windows), None);
    assert!(nowhere_on(Method::PlatformListWsl, Os::Macos).is_some());
    assert_eq!(nowhere_on(Method::LinkedGet, Os::Macos), None);
}

#[test]
fn a_call_cut_off_says_what_was_taken_back() {
    let now = record(&["linked.read"], &[], &[]);
    assert!(matches!(
        taken_back(Some(&now), Method::LinkedGet),
        Refused::Lacks(Lacks {
            by: By::Person,
            ask: Ask::Settings,
            ..
        })
    ));
    let without_the_file = record(&["linked.read"], &["linked.read"], &[]);
    assert_eq!(
        taken_back(Some(&without_the_file), Method::LinkedGet),
        Refused::Unapproved
    );
    let narrowed = record(&["tasks.read"], &["tasks.read"], &[]);
    assert_eq!(
        taken_back(Some(&narrowed), Method::TasksList),
        Refused::Stopped
    );
    assert_eq!(taken_back(None, Method::TasksList), Refused::Stopped);
}

#[test]
fn the_standing_of_a_method_looks_first_at_the_system_and_the_person() {
    let room = tempfile::tempdir().unwrap();
    let doors = untouched(room.path());
    let one = record(&["linked.read", "tasks.read"], &["tasks.read"], &[NOTES]);
    let told = |method| {
        bases(Path::new("/Users/ana"), |bases| {
            standing(&one, method, None, &doors, bases)
        })
    };
    assert_eq!(told(Method::TasksList), Ok(None));
    assert_eq!(
        told(Method::LinkedGet).unwrap().map(|one| one.by),
        Some(By::Person)
    );
}

#[test]
fn the_standing_of_one_file_is_that_of_its_folder() {
    let room = tempfile::tempdir().unwrap();
    let home = room.path();
    let doors = untouched(home);
    let one = record(&["linked.read"], &["linked.read"], &[NOTES]);
    let told = |path| {
        bases(home, |bases| {
            standing(&one, Method::LinkedGet, Some(path), &doors, bases)
        })
    };
    assert_eq!(
        told("{home}/Documents/notes/a.md"),
        Ok(Some(system(Ask::Now)))
    );
    assert_eq!(
        told("{home}/Documents/else/a.md"),
        Err(Refused::Unapproved),
        "a name the person did not approve tells nothing of its folder"
    );
    assert_eq!(told("no such name"), Err(Refused::Invalid));
}

#[test]
fn with_no_file_named_one_place_within_reach_is_enough() {
    let room = tempfile::tempdir().unwrap();
    let home = room.path();
    let told = |linked: &[&str]| {
        let one = record(&["linked.read"], &["linked.read"], linked);
        bases(home, |bases| {
            standing(&one, Method::LinkedList, None, &letting(room.path()), bases)
        })
    };
    assert_eq!(told(&[NOTES, SKILLS]), Ok(None));
    assert_eq!(told(&[NOTES]), Ok(Some(system(Ask::Now))));
    assert_eq!(
        told(&[]),
        Ok(None),
        "with none approved there is nothing barred"
    );
}

#[test]
fn only_an_approved_file_is_named() {
    let one = record(&["linked.read"], &["linked.read"], &[NOTES]);
    let home = std::env::temp_dir();
    let said = |path| bases(&home, |bases| named(&one, path, bases));
    assert_eq!(said(None), Ok(vec![NOTES.to_owned()]));
    let file = "{home}/Documents/notes/a.md";
    assert_eq!(said(Some(file)), Ok(vec![file.to_owned()]));
    assert_eq!(said(Some("{home}/.claude/x.md")), Err(Refused::Unapproved));
    assert_eq!(
        said(Some(NOTES)),
        Ok(vec![NOTES.to_owned()]),
        "a name is asked for as the list told it"
    );
    assert_eq!(
        said(Some("{home}/Documents/else/**")),
        Err(Refused::Invalid)
    );
}

#[test]
fn a_name_that_reaches_every_cloud_is_told_of_each_one() {
    let room = tempfile::tempdir().unwrap();
    let home = room.path();
    let clouds = home.join("Library").join("CloudStorage");
    std::fs::create_dir_all(clouds.join("Dropbox")).unwrap();
    std::fs::create_dir_all(clouds.join("OneDrive")).unwrap();
    const CLOUDS: &str = "{home}/Library/CloudStorage/**";
    let one = record(&["linked.read"], &["linked.read"], &[CLOUDS]);
    let told = |doors: &Doors| {
        bases(home, |bases| {
            (
                standing(&one, Method::LinkedList, None, doors, bases),
                kept(&one.linked, doors, bases),
            )
        })
    };

    let (stands, folders) = told(&letting(home));
    assert_eq!(stands, Ok(Some(system(Ask::Now))));
    assert_eq!(folders.len(), 2);

    letting(home).knock(Some(home), [clouds.join("Dropbox")]);
    let (stands, folders) = told(&letting(home));
    assert_eq!(stands, Ok(None), "one of them is enough");
    let asks: Vec<_> = folders.iter().map(|one| one.ask).collect();
    assert_eq!(asks, [None, Some(Ask::Now)]);
}

#[test]
fn a_file_of_tisty_is_not_named_though_a_pattern_reaches_it() {
    let one = record(
        &["linked.read"],
        &["linked.read"],
        &["{home}/.tisty/data/**"],
    );
    let home = std::env::temp_dir();
    let file = "{home}/.tisty/data/docs/a.md";

    assert_eq!(
        bases(&home, |bases| named(&one, Some(file), bases)),
        Err(Refused::Unapproved)
    );
}

fn told_of(fault: Fault) -> serde_json::Value {
    serde_json::to_value(told_out(fault)).unwrap()
}

#[test]
fn a_computers_name_goes_to_no_plugin() {
    let behind = failed(tisty_core::Error::BehindAPeer {
        device: "Laptop".to_owned(),
        version: 99,
    });

    assert_eq!(told_of(behind), json!({ "code": 13, "message": "behind" }));
}

#[test]
fn every_reason_without_a_name_goes_out() {
    for code in [
        "storeNewer",
        "storeBusy",
        "documentLocked",
        "documentAway",
        "documentBeingWritten",
        "documentHeldOpen",
        "compactionUnjudged",
        "agentHookNoAgent",
        "agentHookChangedSince",
        "agentHookNoMachine",
        "agentHookNameTaken",
        "agentHookUnread",
        "agentHookUnseen",
        "agentHookFoundGone",
        "agentHookFoundSecret",
    ] {
        let fault = because(Refused::Unfit, crate::Refusal::of(code));

        assert_eq!(told_of(fault)["reason"], json!({ "code": code }), "{code}");
    }
}

#[test]
fn a_name_that_tells_nothing_new_is_kept_with_its_reason() {
    for (code, name) in [
        ("docComing", "2026-01-01-trip.md"),
        ("noSuchDoc", "2026-01-01-trip.md"),
        ("documentMoved", "2026-01-01-trip.md"),
        ("documentTooLong", "50.0 MB"),
        ("ideaTooLong", "140"),
        ("agentHookNotFound", "claude"),
        ("agentSkillTaken", "pdf"),
        ("wslUnread", "Ubuntu"),
        ("wslHome", "Ubuntu"),
    ] {
        let fault = told_as(crate::Refusal::about(code, name));

        assert_eq!(
            told_of(fault)["reason"],
            json!({ "code": code, "name": name }),
            "{code}"
        );
    }
}

#[test]
fn a_name_that_may_be_a_path_a_computer_or_a_title_drops_the_whole_reason() {
    for (code, name) in [
        ("internalNamed", "C:/secret"),
        ("cannotWrite", "C:/secret/a.md"),
        ("settingsMoved", "C:/secret/settings.json"),
        ("diaryBehind", "Laptop"),
        ("agentHookUntied", "A private title"),
        ("notKeptBefore", "A private title"),
    ] {
        let fault = told_as(crate::Refusal::about(code, name));

        assert_eq!(
            told_of(fault),
            json!({ "code": -32603, "message": "failed" }),
            "{code}"
        );
    }
}

#[test]
fn a_document_too_big_is_told_as_that_with_no_reason() {
    let too_big = told_as(crate::Refusal::about("documentTooBig", "50.0 MB"));

    assert_eq!(told_of(too_big), json!({ "code": 9, "message": "too-big" }));
}

#[test]
fn a_second_permission_can_still_be_asked_for_only_while_it_is_turned_off() {
    let off = record(&["tasks.read"], &[], &[]);
    let never = record(&[], &[], &[]);

    for (record, ask) in [(&off, Ask::Settings), (&never, Ask::Never)] {
        assert_eq!(
            of(record, "tasks.read"),
            Refused::Lacks(Lacks {
                by: By::Person,
                permission: "tasks.read",
                ask,
            })
        );
    }
}

fn within(under: &Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(under).unwrap() {
        let at = entry.unwrap().path();
        if at.is_dir() {
            within(&at, found);
        } else {
            found.push(at);
        }
    }
}

#[test]
fn a_denial_always_comes_with_what_is_lacking() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut read = 0;
    let mut files: Vec<_> = std::fs::read_dir(&src)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|at| {
            at.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("plugin_")
        })
        .collect();
    within(&src.join("plugins"), &mut files);
    for at in files {
        let name = at.file_name().unwrap().to_string_lossy().into_owned();
        if name.ends_with("_test.rs") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&at) else {
            continue;
        };
        read += 1;
        assert!(
            !text.contains("Refused::Denied"),
            "{name} denies without naming the permission: answer with lacks::of"
        );
    }
    assert!(read > 20);
}

#[test]
fn a_call_that_needs_a_second_permission_says_so_when_only_its_own_is_given() {
    let both: Vec<_> = tisty_plugin::bridge::METHODS
        .iter()
        .filter_map(|(name, method)| Some((*name, *method, method.also()?)))
        .collect();
    assert!(both.iter().any(|(name, ..)| *name == "agents.list"));
    for (name, method, also) in both {
        let own = method.permission();
        let lacks = person(&record(&[own, also], &[own], &[]), method).unwrap();
        assert_eq!(
            (lacks.permission, lacks.ask),
            (also, Ask::Settings),
            "{name}"
        );
        assert_eq!(
            person(&record(&[], &[own, also], &[]), method),
            None,
            "{name}"
        );
    }
}
