use std::path::Path;

use serde_json::json;
use tisty_plugin::calls::Fault;
use tisty_plugin::manifest::Reach;

use super::testing::{record, system};
use super::*;
use crate::plugins::kept::why::{because, failed, told as told_as, told_out};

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
        ("scriptEncoding", "2"),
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
        // Asking whether something was denied denies nothing.
        let text = text.replace("== Refused::Denied", "");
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
