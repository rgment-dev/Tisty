use serde_json::{Value, json};

use super::*;
use crate::accounts::SIGN_IN;
use crate::family;
use crate::manifest::{self, Manifest};
use crate::programs_here::PROGRAMS;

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
            if *id == PROGRAMS {
                asked["programs"] = json!(["git"]);
            }
            asked
        })
        .collect();
    asking(api, json!(asked), contributes)
}

fn asking(api: &str, asked: Value, contributes: Value) -> Result<Manifest, Refusal> {
    manifest::read(said_with(api, asked, contributes).to_string().as_bytes())
}

fn said_with(api: &str, asked: Value, contributes: Value) -> Value {
    json!({
        "id": "helpers", "name": "Helpers", "version": "1.0.0", "api": api,
        "description": "Rows.",
        "author": {"name": "Ana", "url": "https://example.com"},
        "repository": "https://example.com/helpers", "license": "MIT", "tisty": ">=1.62.0",
        "platforms": ["windows"], "permissions": asked, "contributes": contributes,
    })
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
    let of_folders = |more: Value| {
        let mut bar = json!({"id": "send", "title": "Send", "where": "folder", "command": "send"});
        bar.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        json!({"commands": [{"id": "send", "title": "Send"}], "bars": [bar]})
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
            "ui.blocks",
            json!({"blocks": [{"language": "csv", "title": "Table", "entry": "table.html"}]}),
            "a block of a language that is nobody's",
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
        (
            "ui.bars",
            of_folders(json!({"title": "Keep {name}"})),
            "an option that names its folder",
        ),
        (
            "ui.bars",
            of_folders(json!({"when": {"folder": "root"}})),
            "an option for the documents or the folders it is for",
        ),
        (
            "ui.bars",
            of_folders(json!({"when": {"folder": "told"}})),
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

#[test]
fn a_kind_of_notice_of_the_next_minor_asks_for_it_and_none_of_the_first_does() {
    let hears = |api: &str, kind: &str| {
        let asked =
            json!([{"id": "events.hear", "why": "It needs it.", "required": false, "event": kind}]);
        manifest::read(said_with(api, asked, json!({})).to_string().as_bytes())
    };
    for (kind, _) in crate::permission::LATER_EVENTS {
        assert_eq!(behind(hears("1.0.0", kind)), "a kind of notice");
        assert!(hears("1.1.0", kind).is_ok(), "{kind}");
    }
    for kind in crate::permission::EVENTS {
        assert!(hears("1.0.0", kind).is_ok(), "{kind}");
    }
    assert!(hears("1.1.0", "letters").is_err());
}

#[test]
fn the_index_called_map_is_the_one_called_brain_for_who_asks_for_the_next_minor() {
    let read = |api: &str, indices: Value| {
        let mut said = said_with(api, json!([]), json!({}));
        said["documents"] = json!([{
            "kind": "helpers/recipe",
            "marker": {"field": "kind", "value": "helpers/recipe"},
            "madeBy": "person",
            "write": {"mode": "free", "signed": false, "rewrite": "yes", "attach": true},
            "policy": {"indices": indices},
        }]);
        manifest::read(said.to_string().as_bytes())
    };
    let counted = |api: &str, indices: Value| {
        let read = read(api, indices).unwrap();
        read.documents[0].policy.indices.clone()
    };
    let brain = Some(vec!["review".to_owned(), "brain".to_owned()]);
    assert_eq!(counted("1.1.0", json!(["review", "map"])), brain);
    assert_eq!(counted("1.0.0", json!(["review", "brain"])), brain);
    assert_eq!(behind(read("1.0.0", json!(["map"]))), "the index map");
    assert!(read("1.1.0", json!(["map", "brain"])).is_err());
}

const AT_HOME: [&str; 4] = ["nas.local", "nas.lan", "nas.home.arpa", "nas.internal"];

#[test]
fn a_program_called_as_a_name_of_home_is_no_host() {
    let asked = json!([{
        "id": "device.programs", "why": "It needs it.", "required": false,
        "programs": ["localhost", "sync.local"],
    }]);
    assert!(asking("1.1.0", asked.clone(), json!({})).is_ok());
    assert_eq!(behind(asking("1.0.0", asked, json!({}))), "device.programs");
}

#[test]
fn a_name_of_home_is_no_host_for_the_next_minor_and_still_is_for_the_first() {
    let to = |api: &str, host: &str| {
        let asked = json!([{
            "id": "network.fetch", "why": "It needs it.", "required": true,
            "hosts": ["api.example.com", host],
        }]);
        asking(api, asked, json!({}))
    };
    for host in AT_HOME {
        let refused = to("1.1.0", host).err();
        assert_eq!(refused, Some(Refusal::HomeHost(host.to_owned())), "{host}");
        assert!(to("1.0.0", host).is_ok(), "{host}");
    }
    for host in ["local.example.com", "internal.example.com", "nas-local.com"] {
        assert!(to("1.1.0", host).is_ok(), "{host}");
    }
}

#[test]
fn an_account_is_never_of_a_name_of_home_wherever_it_names_it() {
    let service = |at: &str, from: &str, host: &str| {
        let asked = json!([{
            "id": SIGN_IN, "why": "It needs it.", "required": false,
            "accounts": [{
                "signInAt": format!("https://{at}/a"), "keyFrom": format!("https://{from}/t"),
                "hosts": [host],
            }],
        }]);
        asking("1.1.0", asked, json!({}))
    };
    let out = "id.example.com";
    assert!(service(out, out, out).is_ok());
    for host in AT_HOME {
        for said in [
            service(host, out, out),
            service(out, host, out),
            service(out, out, host),
        ] {
            assert_eq!(said.err(), Some(Refusal::HomeHost(host.to_owned())));
        }
    }
}
