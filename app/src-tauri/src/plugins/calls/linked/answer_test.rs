use std::collections::BTreeMap;

use serde_json::json;
use tisty_core::Paths;
use tisty_platform::{Current, Folders};
use tisty_plugin::manifest::Reach;
use tisty_plugin::record::{Grant, Installed};
use tisty_plugin::trust::Provenance;

use super::*;
use crate::plugins::door::pass::let_in;

const A: &str = "{home}/.claude/skills/a.md";
const B: &str = "{home}/.claude/skills/b.md";

fn grant(id: &str) -> Grant {
    Grant {
        id: id.to_owned(),
        required: false,
        reach: Reach::Everything,
        within: None,
    }
}

fn holding(granted: Vec<Grant>) -> Installed {
    Installed {
        id: "kanban-board".to_owned(),
        name: "Kanban".to_owned(),
        version: "1.0.0".to_owned(),
        api: "1.0.0".to_owned(),
        print: "abc".to_owned(),
        provenance: Provenance::Loose,
        sealed_by: None,
        declared: granted.clone(),
        granted,
        guides: BTreeMap::new(),
        linked: Vec::new(),
        stated: tisty_plugin::runs::Stated::default(),
    }
}

fn plan(who: &Installed, method: Method, args: &Value) -> Result<Asked, Refused> {
    let_in(who.clone(), method)?;
    asked(method, args).map_err(|fault| fault.why)
}

fn answer_in(
    paths: &Paths,
    who: &Installed,
    method: Method,
    args: &Value,
) -> Result<Value, Refused> {
    let session = Mutex::new(Session::at(paths.clone()).unwrap());
    answer(
        &session,
        &let_in(who.clone(), method)?,
        method,
        args,
        &|| false,
    )
    .map_err(|fault| fault.why)
}

fn linked_holder(provenance: Provenance, approved: &[&str]) -> Installed {
    let mut record = holding(vec![grant("linked.read")]);
    record.provenance = provenance;
    record.linked = approved.iter().map(|one| (*one).to_owned()).collect();
    record
}

#[test]
fn linked_methods_without_the_grant_are_denied() {
    for method in [Method::LinkedList, Method::LinkedGet] {
        assert!(matches!(
            plan(
                &holding(vec![grant("tasks.read"), grant("docs.read")]),
                method,
                &json!({"path": "a"})
            ),
            Err(Refused::Lacks(_))
        ));
    }
}

#[test]
fn linked_methods_with_the_grant_are_planned() {
    for provenance in [
        Provenance::Loose,
        Provenance::Listed,
        Provenance::Reviewed,
        Provenance::ReviewedToChangeTisty,
    ] {
        let record = linked_holder(provenance, &["{home}/a/**"]);
        assert!(matches!(
            plan(&record, Method::LinkedList, &json!({})),
            Ok(Asked::List)
        ));
        assert!(matches!(
            plan(&record, Method::LinkedGet, &json!({"path": "x.md"})),
            Ok(Asked::Get(path)) if path == "x.md"
        ));
    }
}

#[test]
fn linked_get_without_a_path_is_invalid() {
    let record = linked_holder(Provenance::Reviewed, &["{home}/a/**"]);
    assert!(matches!(
        plan(&record, Method::LinkedGet, &json!({})),
        Err(Refused::Invalid)
    ));
    assert!(matches!(
        plan(&record, Method::LinkedGet, &json!({"path": 3})),
        Err(Refused::Invalid)
    ));
}

#[test]
fn linked_list_with_nothing_approved_brings_no_files() {
    let record = linked_holder(Provenance::Reviewed, &[]);
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::new(tmp.path().join("data"), tmp.path().join("config"));
    assert_eq!(
        answer_in(&paths, &record, Method::LinkedList, &json!({})).unwrap(),
        json!({"items": [], "more": false})
    );
}

fn status_holder(provenance: Provenance, held: &str, approved: &[&str]) -> Installed {
    let mut record = holding(vec![grant(held)]);
    record.provenance = provenance;
    record.linked = approved.iter().map(|one| (*one).to_owned()).collect();
    record
}

#[test]
fn linked_check_without_any_grant_is_denied() {
    assert!(matches!(
        plan(
            &holding(vec![grant("tasks.read"), grant("docs.read")]),
            Method::LinkedCheck,
            &json!({})
        ),
        Err(Refused::Lacks(_))
    ));
}

#[test]
fn linked_check_is_opened_by_linked_status_for_a_loose_or_a_listed_plugin() {
    for provenance in [Provenance::Loose, Provenance::Listed] {
        let record = status_holder(provenance, "linked.status", &["{home}/a/**"]);
        assert!(matches!(
            plan(&record, Method::LinkedCheck, &json!({})),
            Ok(Asked::Check(_))
        ));
    }
}

#[test]
fn linked_check_with_a_path_that_is_not_a_string_is_invalid() {
    let record = status_holder(Provenance::Reviewed, "linked.status", &["{home}/a/**"]);
    for path in [json!(3), json!(true), json!(["x"]), json!({})] {
        assert!(matches!(
            plan(&record, Method::LinkedCheck, &json!({"path": path})),
            Err(Refused::Invalid)
        ));
    }
}

#[test]
fn linked_check_with_the_grant_is_planned_with_the_path_it_names() {
    let record = status_holder(Provenance::Reviewed, "linked.status", &["{home}/a/**"]);
    assert!(matches!(
        plan(&record, Method::LinkedCheck, &json!({})),
        Ok(Asked::Check(None))
    ));
    assert!(matches!(
        plan(&record, Method::LinkedCheck, &json!({"path": "{home}/a/x.md"})),
        Ok(Asked::Check(Some(path))) if path == "{home}/a/x.md"
    ));
}

#[test]
fn a_linked_method_given_what_it_does_not_take_is_invalid_and_says_which() {
    for (method, args) in [
        (Method::LinkedList, json!({"after": "x"})),
        (
            Method::LinkedGet,
            json!({"path": "{home}/a/x.md", "after": "x"}),
        ),
        (Method::LinkedCheck, json!({"after": "x"})),
        (Method::LinkedAsk, json!({"after": "x"})),
    ] {
        let fault = asked(method, &args).unwrap_err();
        assert_eq!(fault, Fault::invalid("after"), "{method:?}");
    }
}

#[test]
fn linked_read_opens_the_check_and_linked_status_does_not_open_the_reading() {
    let reader = status_holder(Provenance::Reviewed, "linked.read", &["{home}/a/**"]);
    let watcher = status_holder(Provenance::Reviewed, "linked.status", &["{home}/a/**"]);
    assert!(matches!(
        plan(&reader, Method::LinkedCheck, &json!({})),
        Ok(Asked::Check(_))
    ));
    for method in [Method::LinkedList, Method::LinkedGet] {
        assert!(matches!(
            plan(&watcher, method, &json!({"path": "a"})),
            Err(Refused::Lacks(_))
        ));
    }
}

#[test]
fn linked_ask_without_any_linked_permission_is_denied() {
    assert!(matches!(
        plan(
            &holding(vec![grant("tasks.read"), grant("docs.read")]),
            Method::LinkedAsk,
            &json!({})
        ),
        Err(Refused::Lacks(_))
    ));
    assert!(matches!(
        plan(&holding(Vec::new()), Method::LinkedAsk, &json!({})),
        Err(Refused::Lacks(_))
    ));
}

#[test]
fn linked_ask_with_linked_status_alone_is_planned_for_a_loose_plugin() {
    let record = status_holder(Provenance::Loose, "linked.status", &["{home}/a/**"]);

    assert!(matches!(
        plan(&record, Method::LinkedAsk, &json!({})),
        Ok(Asked::Places(None))
    ));
}

#[test]
fn linked_ask_is_planned_with_the_patterns_asked() {
    let record = status_holder(Provenance::Reviewed, "linked.read", &[]);

    assert!(matches!(
        plan(&record, Method::LinkedAsk, &json!({"patterns": ["{home}/a/**"]})),
        Ok(Asked::Places(Some(asked))) if asked == ["{home}/a/**"]
    ));
}

#[test]
fn linked_ask_with_patterns_that_are_not_strings_is_invalid() {
    let record = status_holder(Provenance::Loose, "linked.status", &[]);
    for patterns in [json!("x"), json!([3]), json!({})] {
        assert!(matches!(
            plan(&record, Method::LinkedAsk, &json!({"patterns": patterns})),
            Err(Refused::Invalid)
        ));
    }
}

const ASKING: &str = r#"{"id":"kanban-board","name":"Kanban","version":"1.0.0","api":"1.0.0",
    "description":"A board.","author":{"name":"Ana","url":"https://example.com"},"repository":"https://example.com/kanban","license":"MIT","tisty":">=1.0.0","platforms":["windows","macos","linux"],
    "permissions":[{"id":"linked.status","why":"It needs it.","required":false}],
    "contributes":{},
    "linked":["{home}/.claude/skills/**","{home}/.claude/CLAUDE.md","{wsl}/.codex/skills/*"]}"#;

fn installed_asking(paths: &Paths, approved: &[&str]) -> Installed {
    let folder = paths.plugins().join("addons").join("kanban-board");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("manifest.json"), ASKING).unwrap();
    std::fs::write(folder.join("app.js"), b"x").unwrap();
    let contents = BTreeMap::from([
        ("manifest.json".to_owned(), ASKING.as_bytes().to_vec()),
        ("app.js".to_owned(), b"x".to_vec()),
    ]);
    let mut record = status_holder(Provenance::Loose, "linked.status", approved);
    record.print = tisty_plugin::package::Package::from_contents(contents)
        .unwrap()
        .print();
    record
}

#[test]
fn linked_ask_answers_the_targets_the_manifest_names_with_a_place_here() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::new(tmp.path().join("data"), tmp.path().join("config"));
    let record = installed_asking(&paths, &["{home}/.claude/CLAUDE.md"]);
    let home = Current.home().unwrap();

    let got = answer_in(&paths, &record, Method::LinkedAsk, &json!({})).unwrap();

    let skills = home.join(".claude").join("skills").join("**");
    let notes = home.join(".claude").join("CLAUDE.md");
    assert_eq!(
        got,
        json!([
            {"pattern": "{home}/.claude/skills/**", "at": skills.to_string_lossy(), "approved": false, "inside": []},
            {"pattern": "{home}/.claude/CLAUDE.md", "at": notes.to_string_lossy(), "approved": true, "inside": []},
        ])
    );
}

#[test]
fn linked_ask_for_one_pattern_answers_only_that_one() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::new(tmp.path().join("data"), tmp.path().join("config"));
    let record = installed_asking(&paths, &[]);

    let got = answer_in(
        &paths,
        &record,
        Method::LinkedAsk,
        &json!({"patterns": ["{home}/.claude/CLAUDE.md"]}),
    )
    .unwrap();

    assert_eq!(got.as_array().unwrap().len(), 1);
    assert_eq!(got[0]["pattern"], "{home}/.claude/CLAUDE.md");
}

#[test]
fn linked_ask_for_a_pattern_the_manifest_does_not_name_is_invalid() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::new(tmp.path().join("data"), tmp.path().join("config"));
    let record = installed_asking(&paths, &[]);

    let got = answer_in(
        &paths,
        &record,
        Method::LinkedAsk,
        &json!({"patterns": ["{home}/.ssh/**"]}),
    );

    assert_eq!(got, Err(Refused::Invalid));
}

#[test]
fn linked_ask_fails_when_the_package_on_disk_no_longer_matches_the_record() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::new(tmp.path().join("data"), tmp.path().join("config"));
    let record = installed_asking(&paths, &[]);
    let folder = paths.plugins().join("addons").join("kanban-board");
    std::fs::write(folder.join("app.js"), b"tampered").unwrap();

    let got = answer_in(&paths, &record, Method::LinkedAsk, &json!({}));

    assert_eq!(got, Err(Refused::Failed));
}

#[test]
fn one_change_is_planned_the_way_of_a_lone_file_and_two_as_a_group() {
    let who = holding(vec![grant("linked.write"), grant("linked.resolve")]);
    for (method, first, second) in [
        (
            Method::LinkedPropose,
            json!({"path": A, "do": "write", "doc": "d-1"}),
            json!({"path": B, "do": "write", "doc": "d-1"}),
        ),
        (
            Method::LinkedResolve,
            json!({"path": A, "keep": "file"}),
            json!({"path": B, "keep": "neither"}),
        ),
    ] {
        assert!(matches!(
            plan(&who, method, &json!({"changes": [first]})),
            Ok(Asked::Change(_))
        ));
        assert!(matches!(
            plan(&who, method, &json!({"changes": [first, second]})),
            Ok(Asked::Together(all)) if all.len() == 2
        ));
        assert!(matches!(plan(&who, method, &first), Err(Refused::Invalid)));
    }
}

#[test]
fn the_check_opens_to_each_linked_permission_alone_and_to_no_other() {
    let mut who = holding(Vec::new());
    for id in [
        "linked.status",
        "linked.read",
        "linked.write",
        "linked.resolve",
    ] {
        who.granted = vec![grant(id)];
        assert!(
            matches!(
                plan(&who, Method::LinkedCheck, &json!({})),
                Ok(Asked::Check(_))
            ),
            "{id}"
        );
    }
    for granted in [Vec::new(), vec![grant("docs.read")]] {
        who.granted = granted;
        assert!(matches!(
            plan(&who, Method::LinkedCheck, &json!({})),
            Err(Refused::Lacks(_))
        ));
    }
}

#[test]
fn a_call_asks_its_pass_for_each_pattern_it_reaches() {
    let mut who = linked_holder(Provenance::Reviewed, &["{home}/a/**", "{home}/b/**"]);
    let pass = let_in(who.clone(), Method::LinkedList).unwrap();
    assert_eq!(pass.linked(), who.linked);

    let approved = crate::plugins::kept::approved::Approved::default();
    approved.keep([who.clone()]);
    assert!(pass.stands(&approved));

    who.linked.pop();
    approved.keep([who]);
    assert!(!pass.stands(&approved));
}
