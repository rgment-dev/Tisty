use serde_json::{Value, json};

use super::*;
use crate::accounts::SIGN_IN;
use crate::family;
use crate::manifest::{self, Manifest};

fn read(api: &str, permissions: &[&str], contributes: Value) -> Result<Manifest, Refusal> {
    let asked: Vec<Value> = permissions
        .iter()
        .map(|id| {
            let mut asked = json!({"id": id, "why": "It needs it.", "required": false});
            if *id == SIGN_IN {
                asked["accounts"] = json!([{
                    "signInAt": "https://id.example.com/a", "keyFrom": "https://id.example.com/t",
                    "hosts": ["api.example.com"],
                }]);
            }
            asked
        })
        .collect();
    let said = json!({
        "id": "helpers", "name": "Helpers", "version": "1.0.0", "api": api,
        "description": "Rows.",
        "author": {"name": "Ana", "url": "https://example.com"},
        "repository": "https://example.com/helpers", "license": "MIT", "tisty": ">=1.62.0",
        "platforms": ["windows"], "permissions": asked, "contributes": contributes,
    });
    manifest::read(said.to_string().as_bytes())
}

fn behind(got: Result<Manifest, Refusal>) -> &'static str {
    match got {
        Err(Refusal::ApiBehind { what, api }) if api == BY => what,
        other => panic!("{other:?}"),
    }
}

#[test]
fn every_permission_of_the_next_minor_asks_for_it_and_none_of_the_first_does() {
    for rule in family::rules() {
        assert_eq!(brought(rule), Some(BY), "{}", rule.id);
        assert_eq!(behind(read("1.0.0", &[rule.id], json!({}))), rule.id);
        let asked = read("1.1.0", &[rule.id], json!({}));
        assert!(asked.is_ok(), "{}: {asked:?}", rule.id);
    }
    assert!(TABLE.iter().all(|rule| brought(rule).is_none()));
}

#[test]
fn what_a_plugin_adds_with_the_next_minor_asks_for_it_too() {
    let tree = |id: &str, root: &str| json!({"id": id, "root": root});
    let option = |when: Value| {
        json!({
            "commands": [{"id": "send", "title": "Send"}],
            "bars": [{"id": "send", "title": "Send", "where": "doc", "command": "send", "when": when}],
        })
    };
    let card = json!({"id": "client", "title": "Client", "entry": "card.html", "root": "chosen"});
    for (permission, adds, what) in [
        (
            "ui.trees",
            json!({"trees": [tree("clients", "chosen")]}),
            "a tree over the folders chosen",
        ),
        (
            "ui.trees",
            json!({"trees": [tree("agents", "agents"), tree("clients", "chosen")]}),
            "a second tree",
        ),
        (
            "ui.cards",
            json!({"cards": [card]}),
            "a card over the folders chosen",
        ),
        (
            "ui.cards",
            json!({"cards": [{
                "id": "day", "title": "Day", "root": "type", "kind": "diary", "entry": "card.html"
            }]}),
            "a card over a type of document",
        ),
        (
            "ui.bars",
            json!({"create": [{
                "id": "letter", "title": "New letter",
                "starts": [{"id": "blank", "title": "Blank", "source": "starts/x.md"}]
            }]}),
            "a document to start from",
        ),
        (
            "ui.bars",
            option(json!({"filter": {"fields": {"state": "draft"}}})),
            "an option for the documents or the folders it is for",
        ),
        (
            "ui.bars",
            option(json!({"folder": "chosen"})),
            "an option for the documents or the folders it is for",
        ),
    ] {
        let permissions = [permission, "ui.commands"];
        assert_eq!(behind(read("1.0.0", &permissions, adds.clone())), what);
        let asked = read("1.1.0", &permissions, adds);
        assert!(asked.is_ok(), "{what}: {asked:?}");
    }
    let waits = option(json!({"mirror": "kept"}));
    let permissions = ["mirror.out", "ui.bars", "ui.commands"];
    assert_eq!(
        behind(read("1.0.0", &permissions, waits.clone())),
        "mirror.out"
    );
    let asked = read("1.1.0", &permissions, waits);
    assert!(asked.is_ok(), "{asked:?}");
    let first = json!({"trees": [tree("agents", "agents")]});
    assert!(read("1.0.0", &["ui.trees"], first).is_ok());
}
