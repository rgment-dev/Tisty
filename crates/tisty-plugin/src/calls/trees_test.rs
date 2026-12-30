use serde_json::json;

use super::*;
use crate::stands::Stands;
use crate::trees::{Action, Section, Stated, Titled, Tone};

fn titled(id: &str, title: &str) -> Titled {
    Titled {
        id: id.into(),
        title: title.into(),
    }
}

fn section(id: &str, title: &str) -> Section {
    Section {
        id: id.into(),
        title: title.into(),
        icon: None,
    }
}

fn tree() -> Tree {
    Tree {
        id: "agents".into(),
        root: Stands::Agents,
        sections: vec![section("rules", "Rules"), section("skills", "Skills")],
        states: vec![Stated {
            id: "synced".into(),
            title: "Up to date".into(),
            tone: Tone::Ok,
        }],
        notes: vec![titled("only", "Only {name}"), titled("all", "All")],
        actions: vec![Action {
            id: "new-rule".into(),
            title: "New rule".into(),
            command: "rule-new".into(),
        }],
        folder: None,
        page: None,
        opens: Vec::new(),
        hides: Vec::new(),
    }
}

fn said(rows: Value) -> Result<(), Fault> {
    let asked = TreeShow::read(&json!({ "tree": "agents", "rows": rows }))?;
    fits(&tree(), &asked.rows)
}

fn doc(id: usize) -> Value {
    json!({ "kind": "doc", "id": format!("d{id}") })
}

#[test]
fn the_rows_agents_needs_are_taken() {
    let rows = json!([
        { "kind": "folder", "id": "f1", "rows": [
            { "kind": "section", "id": "skills", "rows": [{ "kind": "doc", "id": "d1", "state": "synced" }] },
            { "kind": "section", "id": "rules", "rows": [{ "kind": "folder", "id": "f2", "rows": [
                { "kind": "section", "id": "rules", "rows": [{ "kind": "doc", "id": "d2" }] },
            ] }] },
        ] },
        { "kind": "section", "id": "rules",
          "add": { "action": "new-rule", "choices": [{ "name": "Claude", "value": "claude" }] },
          "rows": [{ "kind": "group", "name": "Claude", "rows": [{ "kind": "doc", "id": "d3", "note": { "id": "only", "name": "Claude" } }] }] },
        { "kind": "section", "id": "skills", "rows": [{ "kind": "doc", "id": "d4", "note": { "id": "all" } }] },
    ]);
    said(rows.clone()).unwrap();
    let asked = TreeShow::read(&json!({ "tree": "agents", "rows": rows })).unwrap();
    assert_eq!(serde_json::to_value(&asked.rows).unwrap(), rows);
}

#[test]
fn a_document_may_wear_an_icon_tisty_draws_and_no_other() {
    let rows = json!([{ "kind": "doc", "id": "d1", "icon": "list-check" }]);
    said(rows.clone()).unwrap();
    let asked = TreeShow::read(&json!({ "tree": "agents", "rows": rows })).unwrap();
    assert_eq!(serde_json::to_value(&asked.rows).unwrap(), rows);
    for icon in ["", "rocket", "Hook", "<svg>"] {
        let rows = json!([{ "kind": "doc", "id": "d1", "icon": icon }]);
        assert_eq!(said(rows), Err(Fault::invalid("rows")), "{icon}");
    }
}

#[test]
fn no_rows_are_a_tree_too() {
    said(json!([])).unwrap();
}

#[test]
fn what_the_manifest_does_not_declare_is_refused() {
    for rows in [
        json!([{ "kind": "section", "id": "hooks", "rows": [] }]),
        json!([{ "kind": "section", "id": "rules", "add": { "action": "gone" }, "rows": [] }]),
        json!([{ "kind": "doc", "id": "d1", "state": "gone" }]),
        json!([{ "kind": "doc", "id": "d1", "note": { "id": "gone" } }]),
        json!([{ "kind": "tisty", "row": "tisty-own" }]),
        json!([{ "text": "free" }]),
        json!([{ "id": "d1" }]),
        json!([{ "kind": "page", "id": "d1" }]),
        json!([{ "kind": "doc", "id": "d1", "rows": [] }]),
        json!([{ "kind": "section", "id": "rules", "rows": [], "title": "Mine" }]),
        json!([{ "kind": "section", "id": "rules", "folder": "f", "rows": [] }]),
        json!([{ "kind": "folder", "id": "f" }]),
        json!("rows"),
    ] {
        assert_eq!(said(rows.clone()), Err(Fault::invalid("rows")), "{rows}");
    }
}

#[test]
fn each_thing_goes_in_one_place() {
    for rows in [
        json!([doc(1), { "kind": "group", "name": "Claude", "rows": [doc(1)] }]),
        json!([{ "kind": "folder", "id": "f", "rows": [{ "kind": "folder", "id": "f", "rows": [] }] }]),
        json!([{ "kind": "section", "id": "rules", "rows": [] }, { "kind": "section", "id": "rules", "rows": [] }]),
        json!([{ "kind": "section", "id": "rules", "rows": [], "add": { "action": "new-rule", "choices": [
            { "name": "A", "value": "a" }, { "name": "B", "value": "a" },
        ] } }]),
    ] {
        assert_eq!(said(rows.clone()), Err(Fault::invalid("rows")), "{rows}");
    }
    said(json!([
        { "kind": "folder", "id": "f", "rows": [{ "kind": "section", "id": "rules", "rows": [] }] },
        { "kind": "section", "id": "rules", "rows": [] },
    ]))
    .unwrap();
}

#[test]
fn a_note_is_given_a_name_when_it_says_one_and_only_then() {
    for note in [
        json!({ "id": "only" }),
        json!({ "id": "all", "name": "Claude" }),
    ] {
        assert!(
            said(json!([{ "kind": "doc", "id": "d1", "note": note }])).is_err(),
            "{note}"
        );
    }
}

#[test]
fn a_name_is_one_line_that_hides_and_reorders_nothing() {
    let long = "a".repeat(LONGEST_NAME + 1);
    for name in ["", " Claude", "a\nb", "a\u{202e}b", long.as_str()] {
        for rows in [
            json!([{ "kind": "group", "name": name, "rows": [] }]),
            json!([{ "kind": "doc", "id": "d1", "note": { "id": "only", "name": name } }]),
            json!([{ "kind": "section", "id": "rules", "rows": [], "add": { "action": "new-rule", "choices": [{ "name": name, "value": "a" }] } }]),
        ] {
            assert!(said(rows).is_err(), "{name:?}");
        }
    }
}

#[test]
fn the_rows_the_levels_and_the_weight_have_a_ceiling() {
    let many = |most: usize| Value::Array((0..most).map(doc).collect());
    said(many(MOST_ROWS)).unwrap();
    assert_eq!(said(many(MOST_ROWS + 1)), Err(Refused::TooBig.into()));

    let deep = |levels: usize| {
        (1..levels).fold(
            json!([doc(0)]),
            |rows, at| json!([{ "kind": "folder", "id": format!("f{at}"), "rows": rows }]),
        )
    };
    said(deep(MOST_LEVELS)).unwrap();
    assert_eq!(said(deep(MOST_LEVELS + 1)), Err(Refused::TooBig.into()));

    let heavy = json!([{ "kind": "doc", "id": "a".repeat(MOST_BYTES) }]);
    assert_eq!(said(heavy), Err(Refused::TooBig.into()));
}

#[test]
fn an_action_is_a_row_of_its_own_and_comes_back_as_it_was_said() {
    let rows = json!([
        { "kind": "action", "id": "new-rule", "state": "synced", "note": { "id": "only", "name": "Claude" } },
        { "kind": "section", "id": "rules", "rows": [{ "kind": "action", "id": "new-rule" }] },
    ]);
    said(rows.clone()).unwrap();
    let asked = TreeShow::read(&json!({ "tree": "agents", "rows": rows })).unwrap();
    assert_eq!(serde_json::to_value(&asked.rows).unwrap(), rows);
}

#[test]
fn an_action_row_says_only_what_the_manifest_declares_once_in_each_place() {
    for rows in [
        json!([{ "kind": "action", "id": "gone" }]),
        json!([{ "kind": "action", "id": "new-rule", "state": "gone" }]),
        json!([{ "kind": "action", "id": "new-rule", "note": { "id": "gone" } }]),
        json!([{ "kind": "action", "id": "new-rule", "note": { "id": "only" } }]),
        json!([{ "kind": "action", "id": "new-rule" }, { "kind": "action", "id": "new-rule" }]),
        json!([{ "kind": "action", "id": "new-rule", "title": "Mine" }]),
        json!([{ "kind": "action", "id": "new-rule", "rows": [] }]),
    ] {
        assert_eq!(said(rows.clone()), Err(Fault::invalid("rows")), "{rows}");
    }
}

#[test]
fn a_tree_takes_five_thousand_rows_six_levels_and_half_a_mebibyte() {
    assert_eq!((MOST_ROWS, MOST_LEVELS, MOST_BYTES), (5_000, 6, 512 * 1024));
}

#[test]
fn a_group_says_a_note_the_manifest_declares() {
    let rows = json!([{ "kind": "group", "name": "pdf", "note": { "id": "only", "name": "Claude" }, "rows": [] }]);
    said(rows.clone()).unwrap();
    let asked = TreeShow::read(&json!({ "tree": "agents", "rows": rows })).unwrap();
    assert_eq!(serde_json::to_value(&asked.rows).unwrap(), rows);
    for note in [json!({ "id": "gone" }), json!({ "id": "only" })] {
        let rows = json!([{ "kind": "group", "name": "pdf", "note": note, "rows": [] }]);
        assert_eq!(said(rows), Err(Fault::invalid("rows")), "{note}");
    }
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn what_a_header_says_becomes_a_name_of_one_line_or_none() {
    assert_eq!(as_a_name(" a\u{202e}b\n c ").as_deref(), Some("a b c"));
    assert_eq!(as_a_name("\u{200b}\t "), None);
    let long = as_a_name(&"x".repeat(LONGEST_NAME + 1)).unwrap();
    assert!(line(&long, LONGEST_NAME));
}
