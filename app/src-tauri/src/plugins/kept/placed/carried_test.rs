use serde_json::json;

use super::*;
use crate::plugins::asking::placed::testing::*;
use crate::plugins::kept::placed::file;
use crate::plugins::kept::placed::standing::same;

#[test]
fn the_folders_of_before_are_kept_as_if_the_person_had_said_yes_to_them() {
    let mut lab = Lab::new();
    let private = tempfile::tempdir().unwrap();
    let record = holding(&["files.read"]);
    lab.folder("notes");
    lab.folder(".ssh");
    let helper = lab.folder(".helper-two");
    let used = |name: &str, at: &str| Used {
        name: name.to_owned(),
        at: at.to_owned(),
        uses: vec![PlaceUse::Read],
        inside: None,
    };
    let keep = |lab: &Lab, all: &[Used]| {
        lab.here(|here| used_here(here, &record, (private.path(), CALLED), all))
    };
    let all = [
        used("notes", "{home}/notes"),
        used("gone", "{home}/gone"),
        used("helper", "{home}/.helper-two"),
        used("shut", "{home}/.ssh"),
    ];
    let kept = keep(&lab, &all).unwrap();
    assert_eq!((kept.len(), kept[0].as_str()), (2, "notes"));
    lab.kept = read(private.path(), &record.id).unwrap();
    assert!(same(&lab.kept.get(&kept[1]).unwrap().at, &helper));
    let args = json!({
        "kind": "folder", "uses": ["read"], "suggest": [{ "place": "notes", "at": "{home}/notes" }],
    });
    assert!(lab.has_all(&record, args));

    // What stands under a name is never written over, and nothing goes past what the plugin was granted.
    assert!(keep(&lab, &all).unwrap().is_empty());
    let less = holding(&["files.pick"]);
    let refused = lab.here(|here| used_here(here, &less, (private.path(), CALLED), &all));
    assert!(matches!(refused, Err(Refused::Lacks(_))));

    let torn = file(private.path(), &record.id);
    std::fs::write(&torn, "{").unwrap();
    assert_eq!(keep(&lab, &all), Err(Refused::Failed));
    assert_eq!(std::fs::read_to_string(&torn).unwrap(), "{");
}

/// Who may keep a place without asking the person. A call of a plugin or of the window is never one of them.
const KEEP_USED: &[&str] = &["carried.rs", "crossing.rs"];

#[test]
fn no_call_of_a_plugin_nor_of_the_window_keeps_a_place_without_asking() {
    fn callers(under: &Path, found: &mut Vec<String>) {
        for entry in std::fs::read_dir(under).unwrap() {
            let at = entry.unwrap().path();
            let name = at.file_name().unwrap().to_string_lossy().into_owned();
            if at.is_dir() {
                callers(&at, found);
            } else if name.ends_with(".rs") && !name.ends_with("_test.rs") {
                let said = std::fs::read_to_string(&at).unwrap().replace("\r\n", "\n");
                let commands = said.split("#[tauri::command").skip(1);
                for one in commands.map(|one| one.split("\n}\n").next().unwrap()) {
                    assert!(
                        !one.contains("keep_used") && !one.contains("used_here"),
                        "{name}"
                    );
                }
                if said.contains("keep_used") {
                    found.push(name);
                }
            }
        }
    }
    let mut found = Vec::new();
    callers(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut found,
    );
    found.sort();
    assert_eq!(found, KEEP_USED);
}
