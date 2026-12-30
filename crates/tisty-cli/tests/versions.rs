use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{Value, json};
use tempfile::TempDir;
use tisty_core::Op;
use tisty_core::agent_left::AllLeft;
use tisty_core::api::documents::entries::Led;
use tisty_core::api::tasks::references::{Asked, RefKind, Reference};
use tisty_core::event::{AgentLeft, Entered, OWN, OwnKept, SCHEMA_VERSION, Thing, Whose};
use tisty_core::plugin_data::{self, PluginData};

use crate::person;

struct Cli {
    home: TempDir,
    binary: PathBuf,
}

struct Run {
    out: String,
    err: String,
    code: i32,
}

struct Current {
    home: TempDir,
}

impl Current {
    fn new() -> Self {
        Self {
            home: tempfile::tempdir().unwrap(),
        }
    }

    fn person(&self) -> person::Person {
        person::Person::at(self.home.path())
    }
}

impl Cli {
    fn earlier() -> Self {
        let named = std::env::var("TISTY_PREVIOUS")
            .expect("TISTY_PREVIOUS names the earlier release's tisty: .github/workflows/versions.yml sets it");
        Self::of(PathBuf::from(named))
    }

    fn of(binary: PathBuf) -> Self {
        Self {
            home: tempfile::tempdir().unwrap(),
            binary,
        }
    }

    fn run(&self, args: &[&str]) -> Run {
        let root = self.home.path();
        let output = Command::new(&self.binary)
            .env("TISTY_DATA", root.join("data"))
            .env("TISTY_CONFIG", root.join("config"))
            .env("TISTY_CACHE", root.join("cache"))
            .env("TZ", "UTC")
            .env("NO_COLOR", "1")
            .env("LANG", "en_US.UTF-8")
            .env_remove("LC_ALL")
            .env_remove("LC_MESSAGES")
            .args(args)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        Run {
            out: String::from_utf8_lossy(&output.stdout).into_owned(),
            err: String::from_utf8_lossy(&output.stderr).into_owned(),
            code: output.status.code().unwrap_or(-1),
        }
    }

    fn ok(&self, args: &[&str]) -> String {
        let run = self.run(args);
        assert_eq!(run.code, 0, "`{}` failed: {}", args.join(" "), run.err);
        run.out
    }
}

fn earlier_schema() -> u32 {
    std::env::var("TISTY_PREVIOUS_SCHEMA")
        .expect("TISTY_PREVIOUS_SCHEMA says which schema the earlier release writes")
        .parse()
        .expect("a schema number")
}

/// 0 for a release from before places said their shape: it reads none and stops only on the schema.
fn earlier_shape() -> u32 {
    std::env::var("TISTY_PREVIOUS_SHAPE")
        .expect("TISTY_PREVIOUS_SHAPE says which shape of place the earlier release arranges")
        .parse()
        .expect("a shape number")
}

fn earlier_accepts() -> Option<(u64, u64, u64, bool)> {
    let said = std::env::var("TISTY_PREVIOUS_ACCEPTS")
        .ok()
        .filter(|said| !said.is_empty())?;
    Some(tisty_core::released(&said).expect("TISTY_PREVIOUS_ACCEPTS is a release, as 1.35.0"))
}

fn earlier_stops_at(needs: &str) -> bool {
    SCHEMA_VERSION > earlier_schema()
        || (earlier_shape() > 0 && tisty_carrier::SHAPE > earlier_shape())
        || earlier_accepts()
            .is_some_and(|accepts| tisty_core::released(needs).expect("a release") > accepts)
}

fn earlier_stops() -> bool {
    earlier_stops_at(tisty_carrier::NEEDS)
}

fn told_to_update(err: &str) -> bool {
    err.contains("newer")
}

fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(here) = pending.pop() {
        for entry in std::fs::read_dir(&here).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_dir() {
                pending.push(entry.path());
            } else {
                let name = entry.path().strip_prefix(dir).unwrap().to_path_buf();
                found.insert(name, std::fs::read(entry.path()).unwrap());
            }
        }
    }
    found
}

fn written_in_turn(shared: &Path) -> (Cli, Current) {
    let met = shared.display().to_string();

    let earlier = Cli::earlier();
    earlier.ok(&["config", "set", "remote", &met]);
    earlier.ok(&["written by the earlier release"]);
    earlier.ok(&["sync"]);

    let current = Current::new();
    let person = current.person();
    person.shares_through(shared);
    person.syncs().unwrap();
    person.syncs().unwrap();
    (earlier, current)
}

#[test]
#[ignore = "needs an earlier release: .github/workflows/versions.yml provides one"]
fn this_build_takes_in_what_an_earlier_release_synced() {
    let shared = tempfile::tempdir().unwrap();

    let (_earlier, current) = written_in_turn(shared.path());

    let seen = current.person().open();
    assert!(seen.contains("written by the earlier release"), "{seen}");
}

#[test]
#[ignore = "needs an earlier release: .github/workflows/versions.yml provides one"]
fn an_earlier_release_and_this_build_share_a_folder_as_far_as_their_schemas_allow() {
    let shared = tempfile::tempdir().unwrap();
    let (earlier, current) = written_in_turn(shared.path());
    current.person().captures("written by this build");
    current.person().syncs().unwrap();
    let before = snapshot(shared.path());

    let run = earlier.run(&["sync"]);

    if earlier_stops() {
        assert_ne!(
            run.code, 0,
            "it carried on beside a newer build: {}",
            run.out
        );
        assert!(told_to_update(&run.err), "{}", run.err);
        assert_eq!(
            snapshot(shared.path()),
            before,
            "an earlier release changed a folder a newer build had written in"
        );
    } else {
        assert_eq!(run.code, 0, "{}", run.err);
        earlier.ok(&["sync", "--confirm", &current.person().device(), "--force"]);
        earlier.ok(&["sync"]);
        let taken = earlier.ok(&["ls", "all"]);
        assert!(taken.contains("written by this build"), "{taken}");
    }
    let kept = earlier.ok(&["ls", "all"]);
    assert!(kept.contains("written by the earlier release"), "{kept}");
    earlier.ok(&["still writing here"]);
}

#[test]
#[ignore = "needs an earlier release: .github/workflows/versions.yml provides one"]
fn an_earlier_release_stops_at_a_place_this_build_arranged_and_leaves_it_as_it_was() {
    // A release that arranges the place as this build does has nothing to stop at.
    if !earlier_stops() {
        return;
    }
    let shared = tempfile::tempdir().unwrap();
    let (earlier, current) = written_in_turn(shared.path());
    current.person().captures("written by this build");
    current.person().syncs().unwrap();
    let said = std::fs::read_to_string(shared.path().join("tisty.toml")).unwrap();
    assert!(
        said.contains(&format!("shape = {}", tisty_carrier::SHAPE)),
        "{said}"
    );
    assert!(
        said.contains(&format!("needs = \"{}\"", tisty_carrier::NEEDS)),
        "{said}"
    );
    let before = snapshot(shared.path());

    let run = earlier.run(&["sync"]);

    assert_ne!(run.code, 0, "it synced beside this build: {}", run.out);
    assert!(told_to_update(&run.err), "{}", run.err);
    assert_eq!(
        snapshot(shared.path()),
        before,
        "an earlier release changed a place this build had arranged"
    );
}

#[test]
#[ignore = "needs an earlier release: .github/workflows/versions.yml provides one"]
fn an_earlier_release_stops_at_a_place_a_machine_left_with_a_word_and_leaves_it_as_it_was() {
    // A release that arranges the place as this build does has nothing to stop at.
    if !earlier_stops() {
        return;
    }
    let shared = tempfile::tempdir().unwrap();
    let (earlier, current) = written_in_turn(shared.path());
    current
        .person()
        .captures("written by this build before it left");
    current.person().syncs().unwrap();
    let data = current.home.path().join("data");
    let key = tisty_core::signing::SigningKey::from_bytes(&[7; 32]);
    let word = tisty_core::moved::said(
        &key,
        tisty_core::moved::Leaving {
            by: &tisty_core::DeviceId(current.person().device()),
            to: "folder:elsewhere",
            at: 1_760_000_000,
            store: &tisty_core::moved::store_of(&data),
            place: "folder",
        },
    );
    std::fs::write(shared.path().join(tisty_core::moved::NAMED), word).unwrap();
    let said = std::fs::read_to_string(shared.path().join("tisty.toml")).unwrap();
    assert!(
        said.contains(&format!("shape = {}", tisty_carrier::SHAPE)),
        "{said}"
    );
    let before = snapshot(shared.path());

    let run = earlier.run(&["sync"]);

    assert_ne!(
        run.code, 0,
        "it synced beside a word it cannot read: {}",
        run.out
    );
    assert!(told_to_update(&run.err), "{}", run.err);
    assert_eq!(
        snapshot(shared.path()),
        before,
        "an earlier release changed a place a machine had left a word in"
    );
    let kept = earlier.ok(&["ls", "all"]);
    assert!(kept.contains("written by the earlier release"), "{kept}");
}

#[test]
#[ignore = "needs an earlier release: .github/workflows/versions.yml provides one"]
fn an_earlier_release_opens_a_history_this_build_wrote_who_signs_and_what_is_sealed_into() {
    let earlier = Cli::earlier();
    earlier.ok(&["written by the earlier release"]);
    let person = person::Person::at(earlier.home.path());
    person.captures("written by this build");
    person.names_who_signs_and_seals();
    person.leaves_an_agent_s_note();
    let store = earlier.home.path().join("data").join("store");
    let before = snapshot(&store);

    let run = earlier.run(&["ls", "all"]);

    if SCHEMA_VERSION > earlier_schema() {
        assert_ne!(run.code, 0, "it read a newer history: {}", run.out);
        assert!(told_to_update(&run.err), "{}", run.err);
        assert_eq!(
            snapshot(&store),
            before,
            "an earlier release changed a history it could not read"
        );
        return;
    }
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(
        run.out.contains("written by the earlier release"),
        "{}",
        run.out
    );
    assert!(run.out.contains("written by this build"), "{}", run.out);
    earlier.ok(&["still writing here"]);
    let kept = earlier.ok(&["ls", "all"]);
    assert!(kept.contains("still writing here"), "{kept}");
    let after = snapshot(&store);
    for (name, was) in &before {
        assert!(
            after.get(name).is_some_and(|now| now.starts_with(was)),
            "an earlier release rewrote {name:?}, where this build said who signs and what is sealed"
        );
    }
}

// One of each way a reference is told: with a note for older builds, and with none.
fn refers_to_all_kinds(person: &person::Person, title: &str) -> Vec<Reference> {
    let task = person.id_of(title);
    let other = person.captures("the other task");
    let asked = [
        Asked {
            target: Some("https://github.com/owner/repo/pull/7".into()),
            title: Some("Fix the round".into()),
            ..Asked::default()
        },
        Asked {
            target: Some(format!("tisty:task/{other}")),
            ..Asked::default()
        },
        Asked {
            agent: Some("codex".into()),
            session: Some("0193f3a2-7d11-7c42-9f0e-2b1a4c5d6e7f".into()),
            computer: Some(tisty_core::DeviceId(person.device())),
            title: Some("The round".into()),
            ..Asked::default()
        },
        Asked {
            kind: Some(RefKind::Worktree),
            repo: Some("github.com/owner/repo".into()),
            branch: Some("fix/round".into()),
            ..Asked::default()
        },
    ];
    let again = Asked {
        title: Some("Fix the round again".into()),
        ..asked[0].clone()
    };
    for one in asked.into_iter().chain([again]) {
        person.refers(task, one);
    }
    referred(person, title)
}

fn referred(person: &person::Person, title: &str) -> Vec<Reference> {
    person.state().tasks[&person.id_of(title)].referred.clone()
}

#[test]
#[ignore = "needs an earlier release: .github/workflows/versions.yml provides one"]
fn an_earlier_release_opens_a_history_with_references_and_gives_every_one_back() {
    // One that stops at the schema reads none of it, as the history of who signs already proves.
    if SCHEMA_VERSION > earlier_schema() {
        return;
    }
    let earlier = Cli::earlier();
    earlier.ok(&["written by the earlier release"]);
    let person = person::Person::at(earlier.home.path());
    let told = refers_to_all_kinds(&person, "written by the earlier release");
    assert_eq!(told.len(), 4);
    let store = earlier.home.path().join("data").join("store");
    let before = snapshot(&store);

    let seen = earlier.ok(&["ls", "all"]);
    earlier.ok(&["still writing here"]);

    assert!(seen.contains("written by the earlier release"), "{seen}");
    let after = snapshot(&store);
    for (name, was) in &before {
        assert!(
            after.get(name).is_some_and(|now| now.starts_with(was)),
            "an earlier release rewrote {name:?}, where this build put references"
        );
    }
    assert_eq!(referred(&person, "written by the earlier release"), told);
    assert!(person.open().contains("still writing here"));
}

#[test]
#[ignore = "needs an earlier release: .github/workflows/versions.yml provides one"]
fn references_cross_a_computer_on_an_earlier_release_and_all_appear_once_it_updates() {
    if earlier_stops() {
        return;
    }
    let shared = tempfile::tempdir().unwrap();
    let (earlier, current) = written_in_turn(shared.path());
    let title = "written by the earlier release";
    let told = refers_to_all_kinds(&current.person(), title);
    current.person().syncs().unwrap();
    earlier.run(&["sync"]);
    earlier.ok(&["sync", "--confirm", &current.person().device(), "--force"]);

    earlier.ok(&["sync"]);
    earlier.ok(&["still writing here"]);
    earlier.ok(&["sync"]);
    current.person().syncs().unwrap();

    assert_eq!(referred(&current.person(), title), told);
    assert!(current.person().open().contains("still writing here"));
    let updated = person::Person::at(earlier.home.path());
    assert_eq!(referred(&updated, title), told);
    let fresh = Current::new();
    fresh.person().shares_through(shared.path());
    fresh.person().syncs().unwrap();
    fresh.person().syncs().unwrap();
    assert_eq!(referred(&fresh.person(), title), told);
}

const KEEPER: &str = "kanban";
const APART: &str = "apart";

fn keeper(loose: bool) -> Whose {
    Whose {
        plugin: KEEPER.into(),
        loose,
    }
}

// One of each way a plugin keeps something: on a task, on nothing, in a drawer of Tisty's, written over and let go.
fn keeps_all_ways(person: &person::Person, title: &str) -> PluginData {
    let task = Thing::Task(person.id_of(title));
    let kept = |loose, drawer: &str, of: Option<&Thing>, key: &str, value| Op::OwnKept {
        d: OwnKept {
            whose: keeper(loose),
            drawer: drawer.into(),
            of: of.cloned(),
            key: key.into(),
            value,
        },
    };
    let words = "x".repeat(plugin_data::LARGEST_VALUE - 2);
    person.wrote(vec![
        kept(false, OWN, Some(&task), "place", Some(json!(1))),
        kept(
            false,
            OWN,
            Some(&task),
            "place",
            Some(json!({ "column": "doing", "at": 2.5 })),
        ),
        kept(false, OWN, None, "largest", Some(json!(words))),
        kept(false, OWN, None, "nothing", Some(Value::Null)),
        kept(false, OWN, None, "gone", Some(json!(1))),
        kept(false, OWN, None, "gone", None),
        kept(false, APART, None, "union", Some(json!(["a", "b"]))),
        kept(true, OWN, None, "loose", Some(json!("by hand"))),
    ]);
    let told = person.state().plugin_data.clone();
    assert_eq!(told.usage(&keeper(false), OWN).keys, 3);
    assert_eq!(told.usage(&keeper(false), APART).keys, 1);
    assert_eq!(told.usage(&keeper(true), OWN).keys, 1);
    told
}

#[test]
#[ignore = "needs an earlier release: .github/workflows/versions.yml provides one"]
fn an_earlier_release_opens_a_history_with_what_plugins_keep_and_gives_all_of_it_back() {
    // One that stops at the schema reads none of it, as the history of who signs already proves.
    if SCHEMA_VERSION > earlier_schema() {
        return;
    }
    let earlier = Cli::earlier();
    let title = "written by the earlier release";
    earlier.ok(&[title]);
    let person = person::Person::at(earlier.home.path());
    let told = keeps_all_ways(&person, title);
    let store = earlier.home.path().join("data").join("store");
    let before = snapshot(&store);

    let seen = earlier.ok(&["ls", "all"]);
    earlier.ok(&["still writing here"]);

    assert!(seen.contains(title), "{seen}");
    let after = snapshot(&store);
    for (name, was) in &before {
        assert!(
            after.get(name).is_some_and(|now| now.starts_with(was)),
            "an earlier release rewrote {name:?}, where this build put what plugins keep"
        );
    }
    assert_eq!(person.state().plugin_data, told);
    assert!(person.open().contains("still writing here"));
}

#[test]
#[ignore = "needs an earlier release: .github/workflows/versions.yml provides one"]
fn what_plugins_keep_crosses_a_computer_on_an_earlier_release_and_appears_once_it_updates() {
    if earlier_stops() {
        return;
    }
    let shared = tempfile::tempdir().unwrap();
    let (earlier, current) = written_in_turn(shared.path());
    let title = "written by the earlier release";
    let told = keeps_all_ways(&current.person(), title);
    current.person().syncs().unwrap();
    earlier.run(&["sync"]);
    earlier.ok(&["sync", "--confirm", &current.person().device(), "--force"]);

    earlier.ok(&["sync"]);
    earlier.ok(&["still writing here"]);
    earlier.ok(&["sync"]);
    current.person().syncs().unwrap();

    assert_eq!(current.person().state().plugin_data, told);
    assert!(current.person().open().contains("still writing here"));
    let updated = person::Person::at(earlier.home.path());
    assert_eq!(updated.state().plugin_data, told);

    // Once updated it writes over it, deletes what it hangs from, and the first computer hears both.
    let gone = updated.id_of(title);
    updated.wrote(vec![
        Op::OwnKept {
            d: OwnKept {
                whose: keeper(false),
                drawer: OWN.into(),
                of: None,
                key: "nothing".into(),
                value: Some(json!("something")),
            },
        },
        Op::TaskDelete { id: gone },
    ]);
    updated.syncs().unwrap();
    current.person().syncs().unwrap();
    let state = current.person().state();
    let left: Vec<_> = state
        .held_for(&keeper(false), OWN)
        .map(|(slot, held)| (slot.key.as_str(), held.value.is_string()))
        .collect();
    assert_eq!(left, [("largest", true), ("nothing", true)]);

    let fresh = Current::new();
    fresh.person().shares_through(shared.path());
    fresh.person().syncs().unwrap();
    fresh.person().syncs().unwrap();
    assert_eq!(fresh.person().state().plugin_data, state.plugin_data);
}

fn leads_an_entry(person: &person::Person) -> (ulid::Ulid, Led) {
    let folder = person.makes_folder("Books", None, None);
    let file = person.writes_doc_in("# Book\n\n## Goals\n\nLearn.\n", folder);
    let state = person.state();
    let id = state.docs.values().find(|one| one.file == file).unwrap().id;
    let names = [("eone".to_owned(), Some("etwo".to_owned()))].into();
    person.does(Op::DocEntry {
        id,
        d: Entered {
            print: "eprint".into(),
            names: Some(names),
            still: None,
        },
    });
    (id, led(person, id))
}

fn led(person: &person::Person, id: ulid::Ulid) -> Led {
    person.state().docs[&id].entries_led.clone()
}

#[test]
#[ignore = "needs an earlier release: .github/workflows/versions.yml provides one"]
fn an_earlier_release_opens_a_history_with_ids_of_entries_and_gives_them_back() {
    if SCHEMA_VERSION > earlier_schema() {
        return;
    }
    let earlier = Cli::earlier();
    earlier.ok(&["written by the earlier release"]);
    let person = person::Person::at(earlier.home.path());
    let (id, told) = leads_an_entry(&person);
    assert!(!told.is_empty());
    let store = earlier.home.path().join("data").join("store");
    let before = snapshot(&store);

    let seen = earlier.ok(&["ls", "all"]);
    earlier.ok(&["still writing here"]);

    assert!(seen.contains("written by the earlier release"), "{seen}");
    let after = snapshot(&store);
    for (name, was) in &before {
        assert!(
            after.get(name).is_some_and(|now| now.starts_with(was)),
            "an earlier release rewrote {name:?}, where this build said which entry an id leads to"
        );
    }
    assert_eq!(led(&person, id), told);
}

#[test]
#[ignore = "needs an earlier release: .github/workflows/versions.yml provides one"]
fn ids_of_entries_cross_a_computer_on_an_earlier_release_and_lead_the_same_once_it_updates() {
    if earlier_stops() {
        return;
    }
    let shared = tempfile::tempdir().unwrap();
    let (earlier, current) = written_in_turn(shared.path());
    let (id, told) = leads_an_entry(&current.person());
    current.person().syncs().unwrap();
    earlier.run(&["sync"]);
    earlier.ok(&["sync", "--confirm", &current.person().device(), "--force"]);

    earlier.ok(&["sync"]);
    earlier.ok(&["still writing here"]);
    earlier.ok(&["sync"]);
    current.person().syncs().unwrap();

    assert_eq!(led(&current.person(), id), told);
    let updated = person::Person::at(earlier.home.path());
    assert_eq!(led(&updated, id), told);
    let fresh = Current::new();
    fresh.person().shares_through(shared.path());
    fresh.person().syncs().unwrap();
    fresh.person().syncs().unwrap();
    assert_eq!(led(&fresh.person(), id), told);
}

fn leaves_words(person: &person::Person, title: &str) -> AllLeft {
    let of = Thing::Task(person.id_of(title));
    let left = |start_here, compacted| Op::AgentLeft {
        d: AgentLeft {
            of: of.clone(),
            start_here,
            compacted,
        },
    };
    person.wrote(vec![
        left(Some(Some("go on".into())), Some(Some("summed".into()))),
        left(Some(None), None),
    ]);
    let told = person.state().agent_left.clone();
    assert_eq!(told.len(), 1);
    told
}

#[test]
#[ignore = "needs an earlier release: .github/workflows/versions.yml provides one"]
fn an_earlier_release_opens_a_history_with_what_agents_leave_and_gives_it_back() {
    if SCHEMA_VERSION > earlier_schema() {
        return;
    }
    let earlier = Cli::earlier();
    let title = "written by the earlier release";
    earlier.ok(&[title]);
    let person = person::Person::at(earlier.home.path());
    let told = leaves_words(&person, title);
    let store = earlier.home.path().join("data").join("store");
    let before = snapshot(&store);

    let seen = earlier.ok(&["ls", "all"]);
    earlier.ok(&["still writing here"]);

    assert!(seen.contains(title), "{seen}");
    let after = snapshot(&store);
    for (name, was) in &before {
        assert!(
            after.get(name).is_some_and(|now| now.starts_with(was)),
            "an earlier release rewrote {name:?}, where this build put what agents leave"
        );
    }
    assert_eq!(person.state().agent_left, told);
    assert!(person.open().contains("still writing here"));
}

#[test]
#[ignore = "needs an earlier release: .github/workflows/versions.yml provides one"]
fn what_agents_leave_crosses_a_computer_on_an_earlier_release_and_appears_once_it_updates() {
    if earlier_stops() {
        return;
    }
    let shared = tempfile::tempdir().unwrap();
    let (earlier, current) = written_in_turn(shared.path());
    let title = "written by the earlier release";
    let told = leaves_words(&current.person(), title);
    current.person().syncs().unwrap();
    earlier.run(&["sync"]);
    earlier.ok(&["sync", "--confirm", &current.person().device(), "--force"]);

    earlier.ok(&["sync"]);
    earlier.ok(&["still writing here"]);
    earlier.ok(&["sync"]);
    current.person().syncs().unwrap();

    assert_eq!(current.person().state().agent_left, told);
    let updated = person::Person::at(earlier.home.path());
    assert_eq!(updated.state().agent_left, told);
    let fresh = Current::new();
    fresh.person().shares_through(shared.path());
    fresh.person().syncs().unwrap();
    fresh.person().syncs().unwrap();
    assert_eq!(fresh.person().state().agent_left, told);
}

fn sealed_in_turn(word: &str, needs: &str, said_by_this_build: impl FnOnce(&Path)) {
    // A folder is never sealed for real: a release that takes this needs meets the word only in a cloud.
    if !earlier_stops_at(needs) {
        return;
    }
    let shared = tempfile::tempdir().unwrap();
    let (earlier, current) = written_in_turn(shared.path());
    current.person().captures("written by this build");
    current.person().syncs().unwrap();
    said_by_this_build(shared.path());
    assert_ne!(
        tisty_carrier::sealing_of(shared.path()),
        tisty_carrier::Sealing::Plain,
        "{word}"
    );
    let before = snapshot(shared.path());

    let run = earlier.run(&["sync"]);

    assert_ne!(run.code, 0, "it synced in a sealed place: {}", run.out);
    assert!(told_to_update(&run.err), "{}", run.err);
    assert_eq!(
        snapshot(shared.path()),
        before,
        "an earlier release changed a place sealed for {word}"
    );
    let kept = earlier.ok(&["ls", "all"]);
    assert!(kept.contains("written by the earlier release"), "{kept}");
}

#[test]
#[ignore = "needs an earlier release: .github/workflows/versions.yml provides one"]
fn an_earlier_release_stops_at_a_place_sealed_to_a_cloud_and_leaves_it_as_it_was() {
    sealed_in_turn("sealed", tisty_carrier::SEALS, |shared| {
        tisty_carrier::seal_word(shared, &tisty_carrier::SealedAs::of("store_one", 0)).unwrap();
    });
}

#[test]
#[ignore = "needs an earlier release: .github/workflows/versions.yml provides one"]
fn an_earlier_release_stops_at_a_place_being_sealed_and_leaves_it_as_it_was() {
    sealed_in_turn("sealing", tisty_carrier::TURNS, |shared| {
        let named = shared.join(tisty_carrier::NAMED);
        let said = std::fs::read_to_string(&named).unwrap();
        let phase = tisty_carrier::phase(tisty_carrier::Turn::On, "dev_a", "n1");
        std::fs::write(&named, tisty_carrier::claimed(&said, &phase).unwrap()).unwrap();
    });
}

fn said_again(shared: &Path, change: impl FnOnce(&str) -> String) {
    let named = shared.join(tisty_carrier::NAMED);
    let said = std::fs::read_to_string(&named).unwrap();
    std::fs::write(&named, change(&said)).unwrap();
}

fn claiming_a_rekey(said: &str) -> String {
    let phase = tisty_carrier::phase(tisty_carrier::Turn::Rekey, "dev_a", "n1");
    tisty_carrier::claimed(said, &phase).unwrap()
}

#[test]
#[ignore = "needs an earlier release: .github/workflows/versions.yml provides one"]
fn an_earlier_release_stops_at_a_place_whose_key_is_turning_and_leaves_it_as_it_was() {
    sealed_in_turn("rekey:", tisty_carrier::REKEYS, |shared| {
        tisty_carrier::seal_word(shared, &tisty_carrier::SealedAs::of("store_one", 0)).unwrap();
        said_again(shared, claiming_a_rekey);
    });
}

#[test]
#[ignore = "needs an earlier release: .github/workflows/versions.yml provides one"]
fn an_earlier_release_stops_at_a_place_whose_key_has_turned_and_leaves_it_as_it_was() {
    sealed_in_turn("rekey:resting", tisty_carrier::REKEYS, |shared| {
        tisty_carrier::seal_word(shared, &tisty_carrier::SealedAs::of("store_one", 1)).unwrap();
        let said = std::fs::read_to_string(shared.join(tisty_carrier::NAMED)).unwrap();
        assert!(said.contains("rekey:resting"), "{said}");
    });
}

fn holding(dir: &Path, words: &str) -> Vec<PathBuf> {
    snapshot(dir)
        .into_iter()
        .filter(|(_, bytes)| String::from_utf8_lossy(bytes).contains(words))
        .map(|(at, _)| at)
        .collect()
}

#[test]
#[ignore = "needs an earlier release: .github/workflows/versions.yml provides one"]
fn an_earlier_release_never_takes_in_a_diary_begun_on_this_build() {
    // One that knows the diary takes it in as its own, and keeps it from its agents itself.
    if !earlier_stops_at(tisty_core::diary::SINCE) {
        return;
    }
    let shared = tempfile::tempdir().unwrap();
    let current = Current::new();
    let person = current.person();
    person.shares_through(shared.path());
    person.syncs().unwrap();
    let day = "2026-11-16".parse().unwrap();
    person.writes_in_the_diary(day, "Paseo con Rina por el cerro.");
    person.syncs().unwrap();
    person.syncs().unwrap();
    assert!(
        !holding(&shared.path().join("docs"), "Paseo con Rina").is_empty(),
        "the diary's words never reached the place, so this proves nothing"
    );

    let earlier = Cli::earlier();
    earlier.ok(&[
        "config",
        "set",
        "remote",
        &shared.path().display().to_string(),
    ]);
    let run = earlier.run(&["sync"]);
    let again = earlier.run(&["sync"]);

    assert_ne!(run.code, 0, "it synced beside a diary: {}", run.out);
    assert!(told_to_update(&run.err), "{}", run.err);
    assert_ne!(again.code, 0, "{}", again.out);
    for words in ["Paseo con Rina", "Diario 2026"] {
        assert_eq!(
            holding(earlier.home.path(), words),
            Vec::<PathBuf>::new(),
            "an earlier release took in the diary and would hand it to its agents"
        );
    }
    earlier.ok(&["written by the earlier release"]);
    let kept = earlier.ok(&["ls", "all"]);
    assert!(kept.contains("written by the earlier release"), "{kept}");
}
