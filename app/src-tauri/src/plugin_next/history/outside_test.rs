use std::path::PathBuf;

use serde_json::{Value, json};
use tisty_core::api::syncing::linked;
use tisty_plugin::calls::files::PlaceKind;
use tisty_plugin::manifest::Reach;
use tisty_plugin::placed::{Placed, Places};
use tisty_plugin::record::Grant;
use tisty_plugin::trust::Provenance;

use super::super::tests::{Room, grant, holding, record, room};
use crate::plugin_placed::standing;

const READS: &[PlaceUse] = &[PlaceUse::Read];
const FILE: &str = "rules/style.txt";
const KEY: &str = "ghp_1234567890abcdefghijklmnopqrstuvwx";

use super::*;

struct Lab {
    room: Room,
    outside: tempfile::TempDir,
}

impl Lab {
    fn with(kind: PlaceKind, uses: &[PlaceUse]) -> Self {
        let lab = Self {
            room: room(),
            outside: tempfile::tempdir().unwrap(),
        };
        let folder = lab.outside.path().join("agents");
        std::fs::create_dir(&folder).unwrap();
        let at = match kind {
            PlaceKind::Folder => folder,
            PlaceKind::Files => {
                std::fs::write(folder.join("one.txt"), "").unwrap();
                folder.join("one.txt")
            }
        };
        let mut all = Places::default();
        all.keep(Placed {
            id: "agents".to_owned(),
            title: "agents".to_owned(),
            kind,
            uses: uses.to_vec(),
            real: at.canonicalize().unwrap(),
            at,
            suggested: None,
            distro: None,
        });
        let kept = lab.room.paths().plugin_places();
        std::fs::create_dir_all(&kept).unwrap();
        std::fs::write(kept.join("scribe.json"), serde_json::to_vec(&all).unwrap()).unwrap();
        lab
    }

    fn new() -> Self {
        Self::with(PlaceKind::Folder, READS)
    }

    fn folder(&self) -> PathBuf {
        self.outside.path().join("agents")
    }

    /// As a round of the mirrors writes it: by where the place leads, said plainly.
    fn writes(&self, file: &str, says: &str) {
        let root = PathBuf::from(standing::shown(&self.folder().canonicalize().unwrap()));
        let at = file.split('/').fold(root, |at, step| at.join(step));
        linked::write_over(&self.room.paths().mirrors(), &at, says.as_bytes(), None).unwrap();
    }

    fn call(&self, name: &str, args: Value) -> Result<Value, Fault> {
        self.room.call(&reader(), name, args)
    }

    fn no(&self, name: &str, args: Value) -> Refused {
        self.call(name, args).unwrap_err().why
    }

    fn copies(&self) -> Vec<Value> {
        let said = self
            .call("history.list", json!({ "of": now(FILE) }))
            .unwrap();
        said["items"].as_array().unwrap().clone()
    }
}

fn reader() -> Installed {
    holding(&["history.read", "history.restore", "files.read"])
}

fn now(file: &str) -> Value {
    json!({ "place": "agents", "file": file })
}

fn then(version: &str) -> Value {
    json!({ "place": "agents", "file": FILE, "version": version })
}

#[test]
fn a_file_of_a_place_has_the_copies_kept_each_time_it_was_written_over() {
    let lab = Lab::new();
    for says in ["one\n", "two\n", "three\n"] {
        lab.writes(FILE, says);
    }

    let copies = lab.copies();
    assert_eq!(copies.len(), 2);
    assert_eq!(copies[1]["of"], then("1"));
    assert_eq!(copies[1]["bytes"], 4);
    let got = lab
        .call("history.get", json!({ "of": copies[1]["of"] }))
        .unwrap();
    assert_eq!(got["text"], "one\n");

    let told = lab
        .call(
            "history.compare",
            json!({ "was": then("1"), "now": now(FILE) }),
        )
        .unwrap();
    let changes: Vec<_> = told["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| &one["text"])
        .collect();
    assert_eq!(changes, ["one", "three"]);
}

#[test]
fn nothing_told_of_a_file_says_where_it_is_or_a_key_it_holds() {
    let lab = Lab::new();
    lab.writes(FILE, &format!("uno\ntoken: {KEY}\n"));
    lab.writes(FILE, "uno\n");
    let calls = [
        ("history.list", json!({ "of": now(FILE) })),
        ("history.get", json!({ "of": then("1") })),
        (
            "history.compare",
            json!({ "was": then("1"), "now": now(FILE) }),
        ),
        (
            "history.compare",
            json!({ "was": { "text": "uno" }, "now": then("1") }),
        ),
    ];
    let folder = standing::shown(&lab.folder().canonicalize().unwrap());
    for (name, args) in calls {
        let said = lab.call(name, args).unwrap().to_string();
        assert!(
            !said.contains(KEY) && !said.contains("ghp_"),
            "{name}: {said}"
        );
        assert!(
            !said.contains(&folder.replace('\\', "\\\\")),
            "{name}: {said}"
        );
    }
    let got = lab.call("history.get", json!({ "of": then("1") })).unwrap();
    assert_eq!(got["veiled"], 1);
}

#[test]
fn it_takes_what_reading_the_file_takes() {
    let list = json!({ "of": now(FILE) });
    let lab = Lab::new();
    lab.writes(FILE, "one\n");
    lab.writes(FILE, "two\n");

    let blind = holding(&["history.read"]);
    let said = lab
        .room
        .call(&blind, "history.list", list.clone())
        .unwrap_err();
    assert_eq!(said.data.unwrap()["lacks"]["permission"], "files.read");
    let other = json!({ "of": { "place": "other", "file": FILE } });
    assert_eq!(lab.no("history.list", other), Refused::Missing);

    let writer = Lab::with(PlaceKind::Folder, &[PlaceUse::In]);
    writer.writes(FILE, "one\n");
    writer.writes(FILE, "two\n");
    assert_eq!(writer.no("history.list", list), Refused::Unapproved);
}

#[test]
fn what_keeps_keys_or_is_a_folder_has_no_history() {
    let lab = Lab::new();
    lab.writes(FILE, "one\n");
    for file in [".ssh/config", "auth.json", ".git-credentials"] {
        lab.writes(file, "one\n");
        lab.writes(file, "two\n");
        assert_eq!(
            lab.no("history.list", json!({ "of": now(file) })),
            Refused::Unfit,
            "{file}"
        );
    }
    let whole = json!({ "of": { "place": "agents" } });
    assert_eq!(lab.no("history.list", whole), Refused::Unfit);
}

#[test]
fn a_folder_that_is_away_gives_the_copies_and_nothing_of_the_file() {
    let lab = Lab::new();
    lab.writes(FILE, "one\n");
    lab.writes(FILE, "two\n");
    std::fs::remove_dir_all(lab.folder()).unwrap();

    assert_eq!(lab.copies().len(), 1);
    let got = lab.call("history.get", json!({ "of": then("1") })).unwrap();
    assert_eq!(got["text"], "one\n");
    let compared = json!({ "was": then("1"), "now": now(FILE) });
    assert_eq!(lab.no("history.compare", compared), Refused::Missing);
    let never = json!({ "of": now("rules/never.txt") });
    assert_eq!(lab.no("history.list", never), Refused::Missing);
}

#[test]
fn a_file_thrown_away_still_has_its_copies_and_one_never_there_has_none() {
    let lab = Lab::new();
    lab.writes(FILE, "one\n");
    lab.writes(FILE, "two\n");
    std::fs::remove_file(lab.folder().join("rules").join("style.txt")).unwrap();

    assert_eq!(lab.copies().len(), 1);
    let never = lab
        .call("history.list", json!({ "of": now("never.txt") }))
        .unwrap();
    assert_eq!(never["items"], json!([]));
}

#[test]
fn a_file_chosen_by_itself_is_named_by_its_place_alone() {
    let lab = Lab::with(PlaceKind::Files, READS);
    lab.writes("one.txt", "one\n");
    lab.writes("one.txt", "two\n");

    let alone = json!({ "of": { "place": "agents" } });
    let said = lab.call("history.list", alone).unwrap();
    // The first copy is of the empty file that was chosen.
    assert_eq!(said["items"].as_array().unwrap().len(), 2);
    let more = json!({ "of": now("one.txt") });
    assert_eq!(lab.no("history.list", more), Refused::Missing);
}

#[test]
fn a_file_behind_a_link_is_not_followed() {
    let lab = Lab::new();
    let elsewhere = lab.outside.path().join("elsewhere");
    std::fs::create_dir(&elsewhere).unwrap();
    std::fs::write(elsewhere.join("style.txt"), "theirs\n").unwrap();
    if !crate::making_links::link(&elsewhere, &lab.folder().join("rules")) {
        return;
    }

    let said = lab.no("history.list", json!({ "of": now(FILE) }));
    assert_eq!(said.word(), "unfit");
}

#[test]
fn a_version_is_named_where_one_is_needed_and_nowhere_else() {
    let lab = Lab::new();
    lab.writes(FILE, "one\n");
    for (name, of) in [("history.list", then("1")), ("history.get", now(FILE))] {
        assert_eq!(
            lab.no(name, json!({ "of": of })),
            Refused::Invalid,
            "{name}"
        );
    }
}

#[test]
fn copies_kept_under_other_capitals_are_found_only_where_the_system_tells_none_apart() {
    use crate::platform::{Current, Facts};
    let lab = Lab::new();
    lab.writes(FILE, "one\n");
    lab.writes(FILE, "two\n");

    let other = json!({ "of": now("Rules/Style.txt") });
    let said = lab.call("history.list", other).unwrap();

    let found = said["items"].as_array().unwrap().len();
    assert_eq!(found, usize::from(Current::NAMES_FOLD_CASE));
}

#[test]
fn a_permission_held_to_a_folder_of_documents_opens_no_copy() {
    let lab = Lab::new();
    lab.writes(FILE, "one\n");
    lab.writes(FILE, "two\n");
    let reads = grant("files.read", Reach::Everything);
    let narrow = grant("history.read", Reach::Folder("Work".to_owned()));
    let chosen = Grant {
        within: Some("Work".to_owned()),
        ..grant("history.read", Reach::Everything)
    };

    for held in [narrow, chosen] {
        let who = record("scribe", Provenance::Reviewed, vec![reads.clone(), held]);
        for (name, args) in [
            ("history.list", json!({ "of": now(FILE) })),
            ("history.get", json!({ "of": then("1") })),
            (
                "history.compare",
                json!({ "was": then("1"), "now": now(FILE) }),
            ),
        ] {
            let said = lab.room.call(&who, name, args).unwrap_err();
            assert_eq!(said.why, Refused::Denied, "{name}");
        }
        let now_alone = json!({ "was": { "text": "two" }, "now": now(FILE) });
        lab.room.call(&who, "history.compare", now_alone).unwrap();
    }
}

#[test]
fn a_file_chosen_for_this_time_is_compared_and_has_no_copies() {
    let lab = Lab::new();
    lab.writes(FILE, "one\n");
    let mut chosen = Places::default();
    let kept = std::fs::read(lab.room.paths().plugin_places().join("scribe.json")).unwrap();
    let all: Places = serde_json::from_slice(&kept).unwrap();
    chosen.keep(Placed {
        id: "picked".to_owned(),
        ..all.get("agents").unwrap().clone()
    });
    let who = holding(&["history.read", "files.read", "files.pick"]);
    let for_once = || chosen.clone();
    let mut past = lab.room.past(&who);
    past.for_once = &for_once;

    let of = json!({ "place": "picked", "file": FILE });
    let args = json!({ "was": { "text": "one\n" }, "now": of });
    let told = past.answered("history.compare", &args).unwrap();
    assert_eq!(told["items"][0]["change"], "same");
    let said = past.answered("history.list", &json!({ "of": of }));
    assert_eq!(said.unwrap_err().why, Refused::Missing);
}
