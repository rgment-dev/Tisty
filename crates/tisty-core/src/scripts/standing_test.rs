use std::path::{Path, PathBuf};

use super::*;
use crate::agents::Reach;
use crate::scripts::{Wanted, approve, forget, owners, set_rest};

const HERE: &str = "this-computer";
const DISTRO: &str = "0a1b2c3d-0000-4000-8000-000000000001";

fn approved(home: &Path, owner: &str, name: &str, place: Option<Place>) -> Approval {
    let wanted = Wanted {
        owner: owner.to_string(),
        name: name.to_string(),
        script: "exit 0\n".to_string(),
        place,
        distro: None,
        seconds: 30,
        manner: Default::default(),
    };
    approve(home, &wanted, jiff::Timestamp::now()).unwrap()
}

fn states(home: &Path) -> Vec<(String, State)> {
    standing(home, "caller")
        .into_iter()
        .map(|one| (one.name, one.state))
        .collect()
}

// One this computer has something to run with, whichever it is.
fn runs_here() -> &'static str {
    ["s.sh", "s.ps1"]
        .into_iter()
        .find(|name| hook_run::interpreter(agents::extension(name).unwrap()).is_ok())
        .expect("no shell here")
}

fn files(under: &Path) -> Vec<(PathBuf, Vec<u8>, std::time::SystemTime)> {
    let mut all = Vec::new();
    let mut left = vec![under.to_path_buf()];
    while let Some(folder) = left.pop() {
        for one in std::fs::read_dir(folder).unwrap() {
            let at = one.unwrap().path();
            match at.is_dir() {
                true => left.push(at),
                false => {
                    let changed = std::fs::metadata(&at).unwrap().modified().unwrap();
                    all.push((at.clone(), std::fs::read(&at).unwrap(), changed));
                }
            }
        }
    }
    all.sort();
    all
}

#[test]
fn a_script_is_named_only_while_its_yes_holds_and_by_its_own_owner() {
    let home = tempfile::tempdir().unwrap();
    let (home, name) = (home.path(), runs_here());
    let key = |owner: &str, line: Option<&str>| approved_key(home, owner, name, line);
    let without = |state: State| Err(Some(state));
    assert_eq!(key("caller", None), Err(None));
    let approval = approved(home, "caller", name, None);
    let said = Ok(format!("caller:{name}"));
    assert_eq!(key("caller", None), said);
    assert_eq!(key("caller", Some("other")), Err(None));
    assert_eq!(key("another", None), Err(None));

    let mut trashed = approval.clone();
    trashed.away = true;
    super::super::written(home, &trashed).unwrap();
    assert_eq!(key("caller", None), said, "its thing may come back");
    for rest in [Rest::Off, Rest::Paused] {
        set_rest(home, "caller", name, Some(rest)).unwrap();
        assert_eq!(key("caller", None), said, "stopped, the yes is still there");
    }
    let copy = crate::scripts::copy(home, &approval);
    std::fs::write(copy, "exit 1\n").unwrap();
    assert_eq!(
        key("caller", None),
        without(State::Changed),
        "while it was paused"
    );

    approved(home, "caller", name, None);
    set_rest(home, "caller", name, Some(Rest::PlaceTaken)).unwrap();
    assert_eq!(key("caller", None), without(State::PlaceTaken));
    approved(home, "caller", name, None);
    assert_eq!(key("caller", None), said);
    forget(home, "caller", name).unwrap();
    assert_eq!(key("caller", None), Err(None));
}

#[test]
fn a_yes_is_listed_with_its_line_its_place_and_its_time() {
    let home = tempfile::tempdir().unwrap();
    let folder = tempfile::tempdir().unwrap();
    let place = Place::of("p1", folder.path()).unwrap();
    let approval = approved(home.path(), "caller", runs_here(), Some(place.clone()));

    assert_eq!(
        standing(home.path(), "caller"),
        [Standing {
            lines: vec![format!("run-script --name caller:{}", approval.name)],
            name: approval.name,
            place: Some(place),
            distro: None,
            seconds: Some(30),
            at: Some(approval.at),
            state: State::Runs,
        }]
    );
    assert!(standing(home.path(), "other").is_empty());
    assert!(standing(home.path(), "..").is_empty());
}

#[test]
fn each_state_is_told_apart_and_an_unread_yes_can_still_be_taken_back() {
    let home = tempfile::tempdir().unwrap();
    let folder = tempfile::tempdir().unwrap();
    let at = folder.path().join("work");
    std::fs::create_dir(&at).unwrap();
    let name = runs_here();
    let place = Place::of("p1", &at).unwrap();
    approved(home.path(), "caller", name, Some(place));
    let is = |state| assert_eq!(states(home.path()), [(name.to_string(), state)]);
    is(State::Runs);

    set_rest(home.path(), "caller", name, Some(Rest::Paused)).unwrap();
    is(State::Paused);
    set_rest(home.path(), "caller", name, Some(Rest::PlaceTaken)).unwrap();
    is(State::PlaceTaken);
    set_rest(home.path(), "caller", name, None).unwrap();
    std::fs::remove_dir(&at).unwrap();
    is(State::PlaceGone);

    let approval = approved(home.path(), "caller", name, None);
    std::fs::write(super::super::copy(home.path(), &approval), "exit 1\n").unwrap();
    is(State::Changed);

    std::fs::write(super::super::record(home.path(), "caller", name), "{").unwrap();
    is(State::Unread);
    assert_eq!(owners(home.path()), ["caller"]);

    assert!(forget(home.path(), "caller", name).unwrap());
    assert!(states(home.path()).is_empty());
    assert!(owners(home.path()).is_empty());
}

#[test]
fn whoever_has_a_yes_is_named_and_a_stray_folder_is_nobody() {
    let home = tempfile::tempdir().unwrap();
    assert!(owners(home.path()).is_empty());
    approved(home.path(), "other", "s.sh", None);
    approved(home.path(), "caller", "t.sh", None);
    approved(home.path(), "caller", "s.sh", None);
    let folder = home.path().join("addon-scripts");
    std::fs::create_dir(folder.join("empty")).unwrap();
    std::fs::create_dir(folder.join("Not An Owner")).unwrap();
    std::fs::write(folder.join("caller").join("notes.json"), "{}").unwrap();

    assert_eq!(owners(home.path()), ["caller", "other"]);
    let names: Vec<String> = states(home.path()).into_iter().map(|one| one.0).collect();
    assert_eq!(names, ["s.sh", "t.sh"]);
}

fn hooked(data: &Path, ledger: &mut Ledger, name: &str, agents: &[&str]) -> HookYes {
    let script = b"exit 0\n";
    let yes = HookYes {
        print: "words".to_string(),
        name: name.to_string(),
        script: crate::attach::printed(script),
        event: "before-tool".to_string(),
        tools: "shell".to_string(),
        timeout: 20,
        agents: agents.iter().map(|one| (*one).to_string()).collect(),
    };
    agents::keep_script(&ledger.scripts(data), &yes, script).unwrap();
    ledger.register_hook(&format!("doc-{name}"), yes.clone());
    ledger.keep(data).unwrap();
    yes
}

#[test]
fn what_was_approved_before_is_listed_with_the_very_line_it_has_and_nothing_of_it_is_written() {
    let data = tempfile::tempdir().unwrap();
    let name = runs_here();
    let mut mine = Ledger::open(data.path(), HERE);
    hooked(
        data.path(),
        &mut mine,
        name,
        &["codex", "copilot@work", "copilot"],
    );
    let mut there = Ledger::of_distro(data.path(), HERE, DISTRO).unwrap();
    there.reached_by(Reach {
        name: "Ubuntu".to_string(),
        home: "/home/x".to_string(),
    });
    hooked(data.path(), &mut there, "guard.sh", &["claude-code"]);
    let before = files(data.path());

    let all = earlier(data.path(), HERE);

    assert_eq!(files(data.path()), before);
    let ids: Vec<_> = all.iter().map(|one| one.distro_id.as_deref()).collect();
    assert_eq!(ids, [None, Some(DISTRO)]);
    assert_eq!(all[0].callers, ["codex", "copilot@work", "copilot"]);
    let listed: Vec<Standing> = all.into_iter().map(|one| one.standing).collect();
    let told: Vec<_> = listed
        .iter()
        .map(|one| (one.name.as_str(), one.distro.as_deref(), one.state))
        .collect();
    assert_eq!(
        told,
        [
            (name, None, State::Runs),
            ("guard.sh", Some("Ubuntu"), State::DistroGone)
        ]
    );
    assert_eq!(
        listed[0].lines,
        [
            format!("run-hook --name {name} --agent codex"),
            format!("run-hook --name {name} --agent copilot"),
        ]
    );
    assert_eq!(
        listed[1].lines,
        [format!(
            "run-hook --name guard.sh --agent claude-code --wsl {DISTRO}"
        )]
    );
    assert_eq!((listed[0].seconds, listed[0].at), (Some(20), None));
}

#[test]
fn an_earlier_yes_whose_copy_changed_or_whose_distro_is_unknown_says_so() {
    let data = tempfile::tempdir().unwrap();
    let mut mine = Ledger::open(data.path(), HERE);
    let yes = hooked(data.path(), &mut mine, runs_here(), &["codex"]);
    std::fs::write(
        agents::script_at(&mine.scripts(data.path()), &yes),
        "exit 1\n",
    )
    .unwrap();
    let mut there = Ledger::of_distro(data.path(), HERE, DISTRO).unwrap();
    hooked(data.path(), &mut there, "guard.sh", &["codex"]);

    let told: Vec<State> = earlier(data.path(), HERE)
        .iter()
        .map(|one| one.standing.state)
        .collect();

    assert_eq!(told, [State::Changed, State::DistroGone][..]);
}

#[test]
fn what_another_computer_approved_is_not_listed_here() {
    let data = tempfile::tempdir().unwrap();
    let mut mine = Ledger::open(data.path(), "another-computer");
    hooked(data.path(), &mut mine, runs_here(), &["codex"]);

    assert!(earlier(data.path(), HERE).is_empty());
}

#[test]
fn a_record_past_any_size_is_said_to_be_unread_and_one_in_capitals_is_not_hidden() {
    let home = tempfile::tempdir().unwrap();
    approved(home.path(), "caller", runs_here(), None);
    let folder = home.path().join("addon-scripts").join("caller");
    let record = folder.join(format!("{}.json", runs_here()));

    std::fs::rename(&record, folder.join("up")).unwrap();
    let capitals = folder.join(format!("{}.JSON", runs_here().to_uppercase()));
    std::fs::rename(folder.join("up"), &capitals).unwrap();
    // Listed just where the system would run it.
    assert_eq!(states(home.path()).len(), usize::from(record.exists()));

    let _ = std::fs::remove_file(&capitals);
    std::fs::write(&record, vec![b' '; 1_100_000]).unwrap();
    assert_eq!(states(home.path())[0].1, State::Unread);
}

#[test]
fn a_place_on_a_distros_share_is_listed_without_reaching_for_it() {
    let home = tempfile::tempdir().unwrap();
    let mut place = Place::of("p1", home.path()).unwrap();
    place.at = r"\\WSL.localhost\Gone\home\x".into();
    approved(home.path(), "caller", runs_here(), Some(place));

    let began = std::time::Instant::now();
    assert_eq!(states(home.path())[0].1, State::Runs);
    assert!(began.elapsed() < std::time::Duration::from_secs(5));
}
