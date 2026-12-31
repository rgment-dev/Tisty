//! Each place Agents goes over with leads to the very folder the old round writes in, whatever the person moved.

#![cfg(tisty_flag = "plugin_api_next")]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use tisty_core::api::syncing::agents::{assistant_root, links};
use tisty_plugin::closed::Shut;
use tisty_plugin::placed::{Leads, Suggested, names};

fn home() -> PathBuf {
    std::env::temp_dir().join("home")
}

fn old_round(moved: &BTreeMap<&'static str, PathBuf>, place: &str) -> Option<PathBuf> {
    let home = home();
    match place {
        "agents" => Some(
            (moved.get("DSH_AGENTS_HOME"))
                .cloned()
                .unwrap_or_else(|| home.join(".agents")),
        ),
        "kiro" => Some(home.join(".kiro")),
        "cline" => Some(home.join(".cline")),
        "antigravity" => Some(assistant_root(&home, moved, "gemini")?.join("config")),
        "antigravity-skills" => Some(home.join(".gemini").join("config")),
        "antigravity-own" => Some(home.join(".gemini").join("antigravity")),
        own => assistant_root(&home, moved, own),
    }
}

fn leads(moved: &BTreeMap<&'static str, PathBuf>, said: &str) -> Option<PathBuf> {
    let env = |name: &str| moved.get(name).cloned();
    match Suggested::read(said)?.leads(&home(), &env)? {
        Leads::To(at) => Some(at),
        Leads::Among(..) => None,
    }
}

fn each_the_same(moved: &BTreeMap<&'static str, PathBuf>) {
    for (place, said) in links().places {
        let was = old_round(moved, &place);
        assert!(was.is_some(), "{place}");
        assert_eq!(leads(moved, &said), was, "{place}");
    }
}

#[test]
fn every_place_has_a_name_that_can_be_asked_for_and_every_link_goes_to_one_of_them() {
    let links = links();
    assert!(!links.places.is_empty());
    for name in links.places.keys() {
        assert!(names(name), "{name}");
    }
    for to in links.mirrors.values().flat_map(|one| &one.to) {
        assert!(links.places.contains_key(&to.place), "{}", to.place);
    }
}

#[test]
fn each_place_is_the_folder_the_old_round_writes_in() {
    each_the_same(&BTreeMap::new());
}

#[test]
fn a_folder_the_person_moved_is_found_where_it_is_now() {
    let all = [
        "CLAUDE_CONFIG_DIR",
        "CODEX_HOME",
        "COPILOT_HOME",
        "DSH_AGENTS_HOME",
        "DSH_HOME",
        "GEMINI_CLI_HOME",
    ];
    let at = |name: &str| std::env::temp_dir().join("moved").join(name);
    each_the_same(&all.iter().map(|name| (*name, at(name))).collect());
    for name in all {
        each_the_same(&BTreeMap::from([(name, at(name))]));
    }
}

#[test]
fn a_folder_said_by_a_path_that_is_not_whole_is_as_never_said() {
    let relative = BTreeMap::from([("CLAUDE_CONFIG_DIR", Path::new("claude").to_path_buf())]);
    let said = &links().places["claude"];
    assert_eq!(leads(&relative, said), Some(home().join(".claude")));
}

#[test]
fn every_file_is_one_an_assistant_obeys_and_none_runs_nor_keeps_passwords() {
    let links = links();
    for (key, link) in &links.mirrors {
        for to in &link.to {
            let root = leads(&BTreeMap::new(), &links.places[&to.place]).unwrap();
            for (whole, part) in [("tidy/SKILL.md", "tidy"), ("rules/one.md", "one")] {
                let at = to.at.replace("{name...}", whole).replace("{name}", part);
                let shut = tisty_plugin::closed::path(&root.join(&at), false);
                assert_eq!(shut, Some(Shut::Obeys), "{key}: {at}");
            }
        }
    }
}
