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

/// The three that are optional: two for what the person may have refused, and one that no manifest may require.
const NEEDS: &[(&str, bool, &str)] = &[
    ("docs.read", true, AGENTS),
    ("mirror.out", true, ""),
    ("mirror.obeyed", false, ""),
    ("mirror.in", true, ""),
    ("files.read", false, ""),
    ("history.read", true, AGENTS),
    ("history.restore", true, AGENTS),
    ("reviews.read", true, AGENTS),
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

fn before(brings: bool) -> Installed {
    let was = package("1.0.0", "1.0.0", WAS);
    let offered: Vec<Grant> = was.offered().iter().map(Grant::of).collect();
    let taken: Vec<Grant> = was.optional().map(Grant::of).filter(|_| brings).collect();
    let read: Vec<Grant> = offered
        .into_iter()
        .filter(|one| one.required || brings)
        .collect();
    choose_each(&was, &taken, &read, &[]).unwrap()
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
