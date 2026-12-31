use serde_json::{Value, json};

use super::*;
use crate::manifest::Root;

fn said(one: Value) -> Narrowed {
    serde_json::from_value(one).unwrap()
}

#[test]
fn each_way_to_narrow_names_its_own_and_no_other() {
    let ways = [
        (json!({}), Reach::Everything),
        (json!({"kind": "diary"}), Reach::Diary),
        (json!({"kind": "ideas"}), Reach::Type("ideas".into())),
        (json!({"folder": "a"}), Reach::Folder("a".into())),
        (json!({"list": "a"}), Reach::List("a".into())),
        (json!({"root": "agents"}), Reach::Root(Root::Agents)),
        (
            json!({"host": "b.example"}),
            Reach::Hosts(vec!["a.example".into(), "b.example".into()]),
        ),
        (json!({"event": "tasks"}), Reach::Event("tasks".into())),
    ];
    for (n, (one, _)) in ways.iter().enumerate() {
        for (m, (_, reach)) in ways.iter().enumerate() {
            assert_eq!(said(one.clone()).fits(reach), n == m, "{one} {reach:?}");
        }
    }
    assert!(said(json!({"kind": "diary"})).fits(&Reach::Type("diary".into())));
}

#[test]
fn two_ways_at_once_are_not_one_and_an_unknown_one_is_not_read() {
    assert!(said(json!({})).is_one() && said(json!({"list": "a"})).is_one());
    assert!(!said(json!({"list": "a", "folder": "b"})).is_one());
    for one in [json!({"where": "a"}), json!({"list": null}), json!("diary")] {
        assert!(serde_json::from_value::<Narrowed>(one).is_err());
    }
}
