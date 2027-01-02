use std::collections::BTreeSet;

use super::*;
use crate::Refusal;
use crate::bridge::{FREE, METHODS, Method, PLUGIN_METHODS, WINDOW_METHODS, published, served};
use crate::manifest::read;
use crate::permission::{Class, TABLE, rule_of};
use crate::record::{Installed, Standing};
use crate::trust::Provenance;

const PERMISSIONS: &[(&str, Class)] = &[
    ("activity.read", Class::Medium),
    ("clock.own", Class::Minimal),
    ("device.programs", Class::Medium),
    ("device.record", Class::Risky),
    ("docs.add", Class::Medium),
    ("docs.organize", Class::Medium),
    ("files.add", Class::Medium),
    ("files.attached", Class::Medium),
    ("files.attached-content", Class::Risky),
    ("files.hear", Class::Minimal),
    ("files.pick", Class::Medium),
    ("files.read", Class::Risky),
    ("history.keep", Class::Minimal),
    ("history.read", Class::Risky),
    ("history.restore", Class::Medium),
    ("mirror.in", Class::Risky),
    ("mirror.obeyed", Class::Critical),
    ("mirror.out", Class::Critical),
    ("mirror.runnable", Class::Critical),
    ("network.local", Class::Risky),
    ("network.signIn", Class::Risky),
    ("network.site", Class::Risky),
    ("processes.keep", Class::Critical),
    ("reviews.propose", Class::Minimal),
    ("reviews.read", Class::Medium),
    ("secrets.pass", Class::Critical),
    ("sends.confirmed", Class::Critical),
    ("settings.state", Class::Medium),
    ("store.synced", Class::Minimal),
    #[cfg(tisty_flag = "plugin_talks")]
    ("talks.open", Class::Critical),
    #[cfg(tisty_flag = "plugin_talks")]
    ("talks.send", Class::Critical),
    ("tasks.change", Class::Medium),
    ("tasks.close", Class::Medium),
];

const DELICATE: &[&str] = &[
    "device.record",
    "mirror.obeyed",
    "mirror.runnable",
    "network.local",
    "secrets.pass",
    "sends.confirmed",
    #[cfg(tisty_flag = "plugin_talks")]
    "talks.send",
];

fn asking(id: &str, required: bool) -> Vec<u8> {
    serde_json::json!({
        "id": "kanban-board", "name": "Kanban", "version": "1.0.0", "api": "1.1.0",
        "description": "A board.", "author": { "name": "Ana", "url": "https://example.com" },
        "repository": "https://example.com/kanban", "license": "MIT", "tisty": ">=1.0.0",
        "platforms": ["windows"], "contributes": {},
        "permissions": [{ "id": id, "required": required, "why": "It needs it." }],
    })
    .to_string()
    .into_bytes()
}

#[test]
fn every_permission_of_the_next_minor_has_the_risk_that_was_agreed() {
    let mut named: Vec<(&str, Class)> = rules().map(|one| (one.id, one.class)).collect();
    named.sort_unstable();
    assert_eq!(named, PERMISSIONS);
}

#[test]
fn a_delicate_one_is_never_asked_for_at_install() {
    let mut optional: Vec<&str> = rules()
        .filter(|one| one.optional_only)
        .map(|one| one.id)
        .collect();
    optional.sort_unstable();
    assert_eq!(optional, DELICATE);
    for &id in DELICATE {
        assert!(read(&asking(id, true)).is_err(), "{id}");
        assert!(read(&asking(id, false)).is_ok(), "{id}");
    }
}

/// Held back alone, it takes nothing else with it: whoever asks for it asks for what is not there.
#[cfg(not(tisty_flag = "plugin_talks"))]
#[test]
fn with_talking_held_back_nothing_of_it_is_there() {
    for id in ["talks.open", "talks.send"] {
        assert!(rule_of(id).is_none(), "{id}");
        assert!(read(&asking(id, false)).is_err(), "{id}");
    }
    assert!(doors().all(|one| !one.name.starts_with("talks.")));
    assert!(rule_of("sends.confirmed").is_some());
}

#[test]
fn none_is_kept_for_tisty_s_own_plugins() {
    assert!(rules().all(|one| !one.changes_tisty && Provenance::Reviewed.allows(one)));
    let reviewed: Vec<&str> = rules()
        .filter(|one| !Provenance::Loose.allows(one))
        .map(|one| one.id)
        .collect();
    let talking: &[&str] = if cfg!(tisty_flag = "plugin_talks") {
        &["talks.open", "talks.send"]
    } else {
        &[]
    };
    assert_eq!(reviewed, talking);
    assert!(rules().all(|one| one.reviewed_only != Provenance::Listed.allows(one)));
}

/// Whether some of what opens it is given, with only those permissions about.
fn opens(door: &Door, given: impl Fn(&str) -> bool) -> bool {
    door.any.is_empty() || door.any.iter().any(|id| given(id))
}

#[test]
fn each_family_answers_with_all_the_others_off() {
    for family in FAMILIES {
        let own = |id: &str| family.permissions.iter().any(|one| one.rule.id == id);
        let out = |id: &str| TABLE.iter().any(|one| one.id == id);
        for door in family.doors {
            assert!(opens(door, |id| own(id) || out(id)), "{}", door.name);
        }
    }
}

#[test]
fn taking_the_permissions_of_one_family_away_shuts_no_other() {
    for gone in FAMILIES.iter().filter(|one| !one.permissions.is_empty()) {
        let taken = |id: &str| gone.permissions.iter().any(|one| one.rule.id == id);
        let others = FAMILIES
            .iter()
            .filter(|one| !std::ptr::eq(one.doors, gone.doors) || one.doors.is_empty());
        for door in others.flat_map(|one| one.doors) {
            assert!(opens(door, |id| !taken(id)), "{}", door.name);
        }
    }
}

#[test]
fn no_family_names_another_in_what_it_declares() {
    let calls = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/calls");
    let named: Vec<String> = std::fs::read_dir(&calls)
        .unwrap()
        .filter_map(|one| one.unwrap().file_name().into_string().ok())
        .filter_map(|name| name.strip_suffix(".rs").map(str::to_owned))
        .collect();
    let read = |name: &str| std::fs::read_to_string(calls.join(format!("{name}.rs"))).unwrap();
    let families: Vec<&String> = named
        .iter()
        .filter(|name| read(name).contains("pub const FAMILY"))
        .collect();
    // Talking may be held back alone.
    let held = usize::from(!cfg!(tisty_flag = "plugin_talks"));
    assert_eq!(families.len(), FAMILIES.len() + held);
    for one in &families {
        for other in families.iter().filter(|other| other != &one) {
            let reached = read(one).contains(&format!("{other}::"));
            assert!(!reached, "{one} takes from {other}");
        }
    }
}

#[test]
fn every_call_is_named_once_and_none_was_there_before() {
    let names: BTreeSet<&str> = doors().map(|one| one.name).collect();
    assert_eq!(doors().count(), names.len());
    let before = METHODS
        .iter()
        .map(|(name, _)| *name)
        .chain(WINDOW_METHODS.iter().map(|(name, _)| *name))
        .chain(PLUGIN_METHODS.iter().map(|(name, _)| *name))
        .chain(FREE.iter().copied())
        .collect::<BTreeSet<_>>();
    assert_eq!(names.intersection(&before).count(), 0);
    let ids: BTreeSet<&str> = rules().chain(TABLE).map(|one| one.id).collect();
    assert_eq!(ids.len(), rules().count() + TABLE.len());
}

/// Whether features.toml leaves it out of what goes to people, whatever this build turned on to test it.
fn ships_off(flag: &str) -> bool {
    include_str!("../../../features.toml")
        .lines()
        .any(|one| one.replace(' ', "") == format!("{flag}=false"))
}

/// The family of talking, whose doors nothing answers yet: only while it does not ship.
fn paused() -> Option<&'static Family> {
    let talks = FAMILIES.iter().find(|family| {
        let own = |id: &str| family.permissions.iter().any(|one| one.rule.id == id);
        own("talks.open")
    });
    talks.filter(|_| ships_off("plugin_talks"))
}

/// What is published answers. A call that is not to go out with the rest is taken out of its family, and with it of the
/// contract and the kit: there is no list of those left shut.
///
/// To see the count: `cargo test -p tisty-plugin --lib the_next_minor_goes_on -- --nocapture`
#[test]
fn the_next_minor_goes_on_only_with_every_call_answered() {
    let held: Vec<&str> = paused()
        .iter()
        .flat_map(|family| family.doors)
        .map(|one| one.name)
        .collect();
    let missing: Vec<&str> = doors()
        .filter(|one| !one.ready && !held.contains(&one.name))
        .map(|one| one.name)
        .collect();
    let all = doors().count() - held.len();
    println!("{} of {all} calls are answered", all - missing.len());
    println!("{} are not yet: {}", missing.len(), missing.join(", "));
    assert!(missing.is_empty(), "nothing answers {missing:?}");

    let contract = include_str!("../../../packages/tisty-api/contract/openrpc.json");
    let contract: serde_json::Value = serde_json::from_str(contract).unwrap();
    let told: Vec<&str> = contract["methods"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["name"].as_str().unwrap())
        .filter(|name| held.contains(name))
        .collect();
    assert!(told.is_empty(), "published and held back: {told:?}");
}

#[cfg(feature = "contract")]
#[test]
fn the_contract_tells_of_the_calls_there_are_and_of_no_other() {
    let contract = crate::calls::contract::openrpc().unwrap();
    let methods = contract["methods"].as_array().unwrap().iter();
    let told: BTreeSet<&str> = methods
        .filter(|one| one["x-tisty-since"] != "1.0")
        .map(|one| one["name"].as_str().unwrap())
        .collect();
    assert_eq!(told, doors().map(|one| one.name).collect());
}

#[test]
fn every_permission_a_call_names_is_there() {
    for one in doors() {
        for id in one.any.iter().chain(one.may) {
            assert!(rule_of(id).is_some(), "{} asks for {id}", one.name);
        }
    }
}

#[test]
fn a_call_with_nothing_behind_it_is_not_there_for_a_plugin() {
    for one in doors() {
        let reached = Method::named(one.name);
        let hears = one.does == Does::Hears;
        assert_eq!(reached.is_some(), one.ready && !hears, "{}", one.name);
    }
}

#[test]
fn what_only_tells_is_judged_again_and_what_changes_something_is_not() {
    let asked: Vec<&str> = doors()
        .filter(|one| one.gives && one.does != Does::Reads)
        .map(|one| one.name)
        .collect();
    assert_eq!(asked, ["files.read", "history.get", "history.compare"]);
    assert!(doors().all(|one| one.gives || one.does != Does::Reads));
}

#[test]
fn a_call_that_is_there_may_be_opened() {
    for one in doors().filter(|one| one.ready && !one.any.is_empty()) {
        assert!(one.any.iter().any(|id| served(id)), "{}", one.name);
    }
}

#[test]
fn a_permission_that_waits_is_told_and_never_given() {
    for one in promised().filter(|one| !one.ready) {
        let id = one.rule.id;
        assert!(published(id) && !served(id), "{id}");
        let manifest = read(&asking(id, false)).unwrap();
        let grant = crate::record::Grant::of(&manifest.permissions[0]);
        let mut held = Installed {
            id: "kanban-board".to_owned(),
            name: "Kanban".to_owned(),
            version: "1.0.0".to_owned(),
            api: "1.1.0".to_owned(),
            print: "abc".to_owned(),
            provenance: Provenance::Loose,
            sealed_by: None,
            declared: vec![crate::record::Grant {
                required: true,
                ..grant.clone()
            }],
            granted: vec![grant],
            guides: std::collections::BTreeMap::new(),
            linked: Vec::new(),
            stated: crate::runs::Stated::default(),
        };
        let refused = Standing::Disabled(Refusal::NotYet(id.to_owned()));
        assert_eq!(held.standing(crate::api::SERVED), refused, "{id}");
        assert!(held.off().is_empty(), "{id}");
        assert!(held.let_go_unserved(), "{id}");
        assert!(held.granted.is_empty(), "{id}");
    }
}

const OF_A_PLUGIN: [&str; 14] = [
    "agents", "brain", "brainsty", "diagram", "diagrams", "diary", "hook", "hooks", "idea",
    "ideas", "mermaid", "rule", "skill", "skills",
];

// A text may speak of the person's agents or of a rule: these say one plugin of Tisty's, or one agent.
#[cfg(feature = "contract")]
const NEVER_TOLD: [&str; 13] = [
    "brainsty", "claude", "codex", "cursor", "diary", "gemini", "hook", "hooks", "idea", "ideas",
    "mermaid", "skill", "skills",
];

fn words_of(name: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    for one in name.chars() {
        if !one.is_alphanumeric() {
            words.push(String::new());
            continue;
        }
        if one.is_uppercase() {
            words.push(String::new());
        }
        if let Some(last) = words.last_mut() {
            last.extend(one.to_lowercase());
        }
    }
    words
}

fn named_after_a_plugin(name: &str) -> bool {
    words_of(name)
        .iter()
        .any(|one| OF_A_PLUGIN.contains(&one.as_str()))
}

#[test]
fn a_name_that_says_a_plugin_is_found_however_it_is_written() {
    for name in [
        "agents.list",
        "HookKept",
        "docs.setDiary",
        "mirror-skills",
        "ideasFlagged",
    ] {
        assert!(named_after_a_plugin(name), "{name}");
    }
    for name in ["talks.open", "TalkAgent", "files.attached-content"] {
        assert!(!named_after_a_plugin(name), "{name}");
    }
}

#[cfg(feature = "contract")]
fn is_answered(word: &str) -> bool {
    match (door(word), rule_of(word)) {
        (Some(door), _) => door.ready,
        (None, Some(_)) => served(word),
        (None, None) => {
            Method::named(word).is_some() || WINDOW_METHODS.iter().any(|(name, _)| *name == word)
        }
    }
}

/// What takes the place of the others, as far as Tisty does not answer it yet.
#[cfg(feature = "contract")]
fn unanswered(instead: &str) -> Vec<&str> {
    let named = instead.split([' ', ',']).filter(|word| word.contains('.'));
    named.filter(|word| !is_answered(word)).collect()
}

#[cfg(feature = "contract")]
#[test]
fn what_is_marked_as_replaced_says_what_to_use_and_tisty_answers_it() {
    use crate::going::{CALLS, IN_MANIFEST};

    for one in CALLS.iter().chain(IN_MANIFEST.iter().map(|(_, one)| one)) {
        assert!(one.instead.contains('.'), "{}", one.name);
        assert_eq!(unanswered(one.instead), Vec::<&str>::new(), "{}", one.name);
    }
    assert_eq!(
        unanswered("docs.get, store.getAll or docs.read"),
        Vec::<&str>::new()
    );
    assert_eq!(unanswered("docs.get and nobody.knows"), ["nobody.knows"]);
    let waits = doors().find(|one| !one.ready);
    assert!(waits.is_none_or(|one| unanswered(one.name) == [one.name]));
}

// An agent is who does something, or whom the person talks with; `agents` is the folder of one plugin.
#[cfg(feature = "contract")]
#[test]
fn nothing_new_is_named_after_a_plugin() {
    use serde_json::Value;

    fn named(schema: &Value, into: &mut BTreeSet<String>) {
        match schema {
            Value::Object(all) => {
                for (key, one) in all {
                    if key == "properties" {
                        into.extend(one.as_object().unwrap().keys().cloned());
                    }
                    if matches!(key.as_str(), "const" | "enum") {
                        into.extend(one.as_str().map(str::to_owned));
                        let each = one.as_array().into_iter().flatten();
                        into.extend(each.filter_map(Value::as_str).map(str::to_owned));
                    }
                    named(one, into);
                }
            }
            Value::Array(all) => all.iter().for_each(|one| named(one, into)),
            _ => {}
        }
    }
    fn reached(value: &Value, schemas: &Value, seen: &mut BTreeSet<String>) {
        match value {
            Value::Object(all) => {
                let name = all.get("$ref").and_then(Value::as_str);
                let name = name.and_then(|it| it.strip_prefix("#/components/schemas/"));
                if let Some(name) = name.filter(|name| seen.insert((*name).to_owned())) {
                    reached(&schemas[name], schemas, seen);
                }
                all.values().for_each(|one| reached(one, schemas, seen));
            }
            Value::Array(all) => all.iter().for_each(|one| reached(one, schemas, seen)),
            _ => {}
        }
    }

    fn told(value: &Value, into: &mut BTreeSet<String>) {
        match value {
            Value::Object(all) => {
                for (key, one) in all {
                    if matches!(key.as_str(), "description" | "summary") {
                        into.extend(one.as_str().map(str::to_owned));
                    }
                    told(one, into);
                }
            }
            Value::Array(all) => all.iter().for_each(|one| told(one, into)),
            _ => {}
        }
    }
    fn come_later(schema: &Value, names: &mut BTreeSet<String>, words: &mut BTreeSet<String>) {
        match schema {
            Value::Object(all) => {
                let fields = all.get("properties").and_then(Value::as_object);
                for (name, one) in fields.into_iter().flatten() {
                    if one["x-tisty-since"] == "1.1" {
                        names.insert(name.clone());
                        told(one, words);
                    }
                }
                all.values().for_each(|one| come_later(one, names, words));
            }
            Value::Array(all) => all.iter().for_each(|one| come_later(one, names, words)),
            _ => {}
        }
    }

    let contract = crate::calls::contract::openrpc().unwrap();
    let schemas = &contract["components"]["schemas"];
    let (mut new, mut types, mut words) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    come_later(&contract, &mut new, &mut words);
    for method in contract["methods"].as_array().unwrap() {
        if method["x-tisty-since"] == "1.1" {
            new.insert(method["name"].as_str().unwrap().to_owned());
            told(method, &mut words);
            reached(&method["result"], schemas, &mut types);
            reached(&method["x-tisty-args"], schemas, &mut types);
        }
    }
    // The page of Settings that 1.0 already opens by that name.
    let old = ("SettingsSection", "agents");
    for one in &types {
        let mut its = BTreeSet::new();
        named(&schemas[one], &mut its);
        new.extend(
            its.into_iter()
                .filter(|it| (one.as_str(), it.as_str()) != old),
        );
        told(&schemas[one], &mut words);
    }
    new.extend(types);
    new.extend(rules().map(|one| one.id.to_owned()));
    assert!(new.len() > 300, "{}", new.len());
    let wrong: Vec<&String> = new.iter().filter(|one| named_after_a_plugin(one)).collect();
    assert!(wrong.is_empty(), "{wrong:?}");

    assert!(words.len() > 300, "{}", words.len());
    let says = |one: &&String| {
        let mut said = one.split(|it: char| !it.is_alphanumeric());
        said.any(|word| NEVER_TOLD.contains(&word.to_lowercase().as_str()))
    };
    let wrong: Vec<&String> = words.iter().filter(says).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_plugin_told_of_alarms_or_folders_has_the_page_that_hears_them() {
    let pages = |id: &str| {
        let manifest = format!(
            r#"{{"id":"kanban-board","name":"Kanban","version":"1.0.0","api":"1.1.0","description":"A board.","author":{{"name":"Ana","url":"https://example.com"}},"repository":"https://example.com/kanban","license":"MIT","tisty":">=1.0.0","platforms":["linux"],"permissions":[{{"id":"{id}","why":"It needs it.","required":false}}],"contributes":{{}}}}"#
        );
        let manifest = crate::manifest::read(manifest.as_bytes()).unwrap();
        manifest.entries().contains(crate::contributes::MAIN_ENTRY)
    };
    assert!(pages("clock.own") && pages("files.hear"));
    assert!(!pages("history.keep"));
}

#[test]
fn only_these_calls_of_the_next_minor_leave_tisty_and_each_by_its_own_way() {
    let leaving: Vec<_> = doors()
        .filter(|door| door.exit != Exit::Stays)
        .map(|door| (door.name, door.exit))
        .collect();
    let told = [
        ("mirror.set", Exit::Beyond),
        ("mirror.run", Exit::Unseen),
        ("mirror.pause", Exit::Unseen),
        ("mirror.drop", Exit::Beyond),
        ("files.setAside", Exit::Beyond),
        ("files.putBack", Exit::Beyond),
        ("network.signIn", Exit::Beyond),
        ("processes.keep", Exit::Beyond),
    ];
    assert_eq!(leaving, told);
}
