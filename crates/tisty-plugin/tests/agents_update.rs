//! Going to the version of Agents made of the general calls asks nothing, and gives nothing the person had refused.

#![cfg(all(tisty_flag = "plugin_api_next", feature = "testing"))]

use std::collections::BTreeMap;

use tisty_plugin::family::testing::early;
use tisty_plugin::install::choose_each;
use tisty_plugin::package::Package;
use tisty_plugin::record::{Grant, Installed};
use tisty_plugin::trust::Provenance;
use tisty_plugin::update::{Update, update};
use tisty_plugin::{Admission, admit};

const AGENTS: &str = r#","root":"agents""#;

const WAS: &[(&str, bool, &str)] = &[
    ("docs.read", true, AGENTS),
    ("agents.read", true, ""),
    ("agents.resolve", true, ""),
    ("agents.write", true, ""),
    ("agents.hooks", true, ""),
    ("agents.import", false, ""),
];

/// Only what it reads its documents with is required: without any other one, only what that one is for is gone.
const NEEDS: &[(&str, bool, &str)] = &[
    ("docs.read", true, AGENTS),
    ("mirror.out", false, ""),
    ("mirror.obeyed", false, ""),
    ("mirror.in", false, ""),
    ("files.read", false, ""),
    ("history.read", false, AGENTS),
    ("history.restore", false, AGENTS),
    ("reviews.read", false, AGENTS),
    ("agents.import", false, ""),
];

fn package(version: &str, api: &str, asks: &[(&str, bool, &str)]) -> Admission {
    let asks: Vec<String> = asks
        .iter()
        .map(|(id, required, more)| {
            format!(r#"{{"id":"{id}","why":"It needs it.","required":{required}{more}}}"#)
        })
        .collect();
    let manifest = format!(
        r#"{{"id":"kanban-board","name":"Kanban","version":"{version}","api":"{api}","description":"A board.","author":{{"name":"Ana","url":"https://example.com"}},"repository":"https://example.com/kanban","license":"MIT","tisty":">=1.0.0","platforms":["windows","macos","linux"],"permissions":[{}],"contributes":{{}}}}"#,
        asks.join(",")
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

/// The person lets it all in but that one.
fn chosen_but(of: &Admission, refused: Option<&str>) -> Installed {
    let let_in = |one: &Grant| Some(one.id.as_str()) != refused;
    let taken: Vec<Grant> = of.optional().map(Grant::of).filter(let_in).collect();
    let read: Vec<Grant> = (of.offered().iter().map(Grant::of))
        .filter(let_in)
        .collect();
    choose_each(of, &taken, &read, &[]).unwrap()
}

fn before(brings: bool) -> Installed {
    let refused = (!brings).then_some("agents.import");
    chosen_but(&package("1.0.0", "1.0.0", WAS), refused)
}

fn holds(record: &Installed, id: &str) -> bool {
    record.granted.iter().any(|one| one.id == id)
}

fn goes_over(brings: bool) -> Installed {
    let _early = early();
    match update(&before(brings), &package("2.0.0", "1.1.0", NEEDS)).unwrap() {
        Update::Ready(record) => record,
        Update::Paused(paused) => {
            let asked: Vec<&str> = paused.asks.iter().map(|one| one.id.as_str()).collect();
            panic!("it stops and asks for {asked:?}")
        }
    }
}

#[test]
fn who_turned_bringing_off_is_neither_stopped_nor_asked_and_reads_no_more_files_than_before() {
    let after = goes_over(false);
    for (id, ..) in NEEDS {
        let refused = ["files.read", "agents.import"].contains(id);
        assert_eq!(holds(&after, id), !refused, "{id}");
    }
}

#[test]
fn who_brings_files_goes_on_bringing_them() {
    let after = goes_over(true);
    assert!(NEEDS.iter().all(|(id, ..)| holds(&after, id)));
}

#[test]
fn each_but_reading_its_documents_can_be_refused_alone_and_takes_no_other_with_it() {
    let _early = early();
    let new = package("2.0.0", "1.1.0", NEEDS);
    let required: Vec<&str> = new.required().map(|one| one.rule.id).collect();
    assert_eq!(required, ["docs.read"]);
    for (refused, ..) in NEEDS.iter().filter(|(id, ..)| *id != "docs.read") {
        let record = chosen_but(&new, Some(refused));
        for (id, ..) in NEEDS {
            assert_eq!(holds(&record, id), id != refused, "{id} without {refused}");
        }
    }
}
