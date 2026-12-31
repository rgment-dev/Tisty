use std::path::{Path, PathBuf};
use std::time::Instant;

use tisty_platform::{Current, Facts, Tether};

use super::*;
use crate::event::Thing;

struct Home {
    home: tempfile::TempDir,
    cache: tempfile::TempDir,
}

impl Home {
    fn new() -> Self {
        Self {
            home: tempfile::tempdir().unwrap(),
            cache: tempfile::tempdir().unwrap(),
        }
    }

    fn home(&self) -> &Path {
        self.home.path()
    }

    fn approves(&self, wanted: &Wanted) -> Approval {
        approve(self.home(), wanted, jiff::Timestamp::now()).unwrap()
    }

    fn ready(&self, approval: &Approval) -> Result<Ready, NotRun> {
        self.ready_by(approval, None)
    }

    fn ready_by(&self, approval: &Approval, line: Option<&str>) -> Result<Ready, NotRun> {
        let line = approval.line(line).unwrap();
        ready(self.home(), self.cache.path(), approval, &line)
    }

    fn refused(&self, approval: &Approval) -> NotRun {
        match self.ready(approval) {
            Err(why) => why,
            Ok(_) => panic!("it was ready to run"),
        }
    }
}

fn pick(bash_script: &str, powershell_script: &str) -> (&'static str, String) {
    if crate::platform::bash().is_some() {
        return ("s.sh", bash_script.to_string());
    }
    assert!(crate::platform::powershell().is_some(), "no shell here");
    ("s.ps1", powershell_script.to_string())
}

fn wanted(owner: &str, name: &str, script: &str) -> Wanted {
    Wanted {
        owner: owner.to_string(),
        name: name.to_string(),
        script: script.to_string(),
        place: None,
        distro: None,
        seconds: 30,
        manner: Manner::default(),
    }
}

fn saying(word: &str) -> Wanted {
    let (name, script) = pick(
        &format!("printf {word}"),
        &format!("[Console]::Out.Write('{word}')"),
    );
    wanted("caller", name, &script)
}

fn read(ready: Ready, at_most: usize) -> (Ran, Output) {
    let held = Held {
        stopped: &|| false,
        tied: &|child| Current.tethered(child),
        lets_go: false,
    };
    ready
        .read(Vec::new(), at_most, Instant::now(), held)
        .unwrap()
}

fn said(ready: Ready) -> String {
    String::from_utf8(read(ready, 4096).1.bytes).unwrap()
}

fn leaves(folder: &Path) -> Vec<String> {
    let mut all: Vec<String> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .map(|one| one.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    all.sort();
    all
}

fn linked_folder(from: &Path, to: &Path) -> bool {
    let made = match Current::BACKSLASH_PATHS {
        true => std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(from)
            .arg(to)
            .output(),
        false => std::process::Command::new("ln")
            .arg("-s")
            .arg(to)
            .arg(from)
            .output(),
    };
    made.is_ok_and(|made| made.status.success())
}

#[test]
fn a_yes_covers_only_the_very_thing_approved() {
    let home = Home::new();
    let place = tempfile::tempdir().unwrap();
    let mut asked = wanted("caller", "s.sh", "echo a\n");
    asked.place = Some(Place::of("p1", place.path()).unwrap());
    let approval = home.approves(&asked);

    assert!(approval.covers(&asked));
    let changed = |change: &dyn Fn(&mut Wanted)| {
        let mut other = asked.clone();
        change(&mut other);
        approval.covers(&other)
    };
    assert!(!changed(&|one| one.script = "echo b\n".into()));
    assert!(!changed(&|one| one.name = "t.sh".into()));
    assert!(!changed(&|one| one.owner = "other".into()));
    assert!(!changed(&|one| one.seconds = 31));
    assert!(!changed(&|one| one.place = None));
    assert!(!changed(
        &|one| one.place = Some(Place::of("p2", place.path()).unwrap())
    ));
}

#[test]
fn only_the_program_there_was_at_the_yes_runs_it() {
    let home = Home::new();
    let mut approval = home.approves(&saying("one"));
    let runner = Runner::of(&approval.name, None).unwrap();
    assert_eq!(approval.runner.as_ref(), Some(&runner));
    let ready = home.ready(&approval).unwrap();
    let Way::Here { command, .. } = &ready.way else {
        panic!("it runs somewhere else");
    };
    assert_eq!(command.get_program(), runner.program);

    let gone = Runner {
        program: home.home().join("gone"),
        ..runner
    };
    for other in [Some(gone), None] {
        approval.runner = other;
        assert_eq!(home.refused(&approval), NotRun::NoInterpreter);
        written(home.home(), &approval).unwrap();
        let state = standing(home.home(), "caller").remove(0).state;
        assert_eq!(state, State::NoInterpreter);
    }
}

#[test]
fn one_paused_and_dropped_by_its_owner_is_remembered_until_a_yes_or_the_person_takes_it_back() {
    let home = Home::new();
    let (home, name) = (&home, "s.sh");
    let asked = wanted("caller", name, "echo a\n");
    let paused = || was_paused(home.home(), "caller", name);
    let pauses_and_drops = || {
        home.approves(&asked);
        assert!(!paused());
        set_rest(home.home(), "caller", name, Some(Rest::Paused)).unwrap();
        assert!(paused());
        assert!(dropped(home.home(), "caller", name).unwrap());
        assert_eq!(kept(home.home(), "caller", name), Kept::Absent);
        assert!(paused() && owners(home.home()).is_empty());
        assert!(!dropped(home.home(), "caller", name).unwrap());
        assert!(paused());
    };
    pauses_and_drops();
    pauses_and_drops();
    forget(home.home(), "caller", name).unwrap();
    assert!(!paused());

    home.approves(&asked);
    assert!(dropped(home.home(), "caller", name).unwrap());
    assert!(!paused());
}

#[test]
fn approving_again_replaces_the_yes_and_removes_the_earlier_copy() {
    let home = Home::new();
    let first = home.approves(&saying("first"));
    assert_eq!(said(home.ready(&first).unwrap()), "first");

    let second = home.approves(&saying("second"));

    assert_eq!(
        kept(home.home(), "caller", &second.name),
        Kept::Here(Box::new(second.clone()))
    );
    assert!(!copy(home.home(), &first).exists());
    assert_eq!(said(home.ready(&second).unwrap()), "second");
}

#[test]
fn one_yes_to_several_keeps_all_of_them_or_leaves_all_as_they_were() {
    let home = Home::new();
    let one = |name: &str, script: &str| wanted("caller", name, script);
    home.approves(&one("a.sh", "echo before"));
    let blocked = record(home.home(), "caller", "c.sh");
    std::fs::create_dir_all(&blocked).unwrap();
    let all = [
        one("a.sh", "echo after"),
        one("b.sh", "true"),
        one("c.sh", "true"),
    ];
    let now = jiff::Timestamp::now();

    assert!(approve_all(home.home(), &all, now).is_err());
    let Kept::Here(before) = kept(home.home(), "caller", "a.sh") else {
        panic!("the earlier yes is gone");
    };
    assert!(before.covers(&one("a.sh", "echo before")));
    assert!(copy(home.home(), &before).exists());
    assert_eq!(kept(home.home(), "caller", "b.sh"), Kept::Absent);

    std::fs::remove_dir(&blocked).unwrap();
    assert_eq!(approve_all(home.home(), &all, now).unwrap().len(), 3);
    assert!(!copy(home.home(), &before).exists());
}

#[test]
fn what_stops_with_its_owner_goes_on_with_it_and_what_the_person_paused_does_not() {
    let home = Home::new();
    let one = |name: &str| wanted("caller", name, "exit 0");
    for name in ["a.sh", "b.sh"] {
        home.approves(&one(name));
    }
    set_rest(home.home(), "caller", "a.sh", Some(Rest::Paused)).unwrap();
    let rests = || {
        ["a.sh", "b.sh"].map(|name| match kept(home.home(), "caller", name) {
            Kept::Here(one) => one.rest,
            _ => panic!("it was forgotten"),
        })
    };

    off_all(home.home(), "caller", true).unwrap();
    assert_eq!(rests(), [Some(Rest::Paused), Some(Rest::Off)]);
    let Kept::Here(stopped) = kept(home.home(), "caller", "b.sh") else {
        panic!("it was forgotten");
    };
    assert_eq!(home.refused(&stopped), NotRun::Paused);

    off_all(home.home(), "caller", false).unwrap();
    assert_eq!(rests(), [Some(Rest::Paused), None]);
}

#[test]
fn one_that_cannot_be_stopped_leaves_no_other_running() {
    let home = Home::new();
    for name in ["a.sh", "b.sh", "c.sh"] {
        home.approves(&wanted("caller", name, "exit 0"));
    }
    let mut met = Vec::new();
    let told = each(home.home(), "caller", |name| {
        met.push(name.to_owned());
        match name {
            "a.sh" => Err(Unfit::Name),
            _ => Ok(true),
        }
    });
    assert!(matches!(told, Err(Unfit::Name)));
    assert_eq!(met, ["a.sh", "b.sh", "c.sh"]);
}

#[test]
fn a_script_waits_with_what_it_hangs_from_in_the_trash_and_goes_with_it_for_good() {
    use crate::event::{DeviceId, DocAdd, Event, Op};
    let home = Home::new();
    let mut state = crate::State::default();
    let doc = ulid::Ulid::generate();
    let tell = |state: &mut crate::State, op| {
        let device = DeviceId("here".into());
        state.apply(&Event::new(device, jiff::Timestamp::now(), op));
    };
    let d = DocAdd {
        step_of: None,
        wrote: None,
        guest: false,
        sown: false,
        made: None,
        by: None,
        said: None,
        file: "plan".into(),
        order: "a0".into(),
        folder: None,
        page_of: None,
        task_of: None,
        edited: None,
        born_open: false,
    };
    tell(&mut state, Op::DocAdd { id: doc, d });
    let (leaf, script) = pick("true", "exit 0");
    let named = |one: &str| leaf.replacen('s', one, 1);
    let hung = |name: &str, of: Option<Thing>| {
        let mut one = wanted("caller", &named(name), &script);
        one.manner.of = of;
        home.approves(&one)
    };
    let approval = hung("doc", Some(Thing::Doc(doc)));
    hung("entry", Some(Thing::Entry(doc, "one".into())));
    hung("later", Some(Thing::Unknown("star:1".into())));
    hung("free", None);
    let left = || -> Vec<String> {
        let all = standing(home.home(), "caller");
        all.into_iter().map(|one| one.name).collect()
    };

    let stands = |name: &str| {
        let all = standing(home.home(), "caller");
        all.into_iter()
            .find(|one| one.name == named(name))
            .unwrap()
            .state
    };

    follow(home.home(), &crate::State::default());
    follow(home.home(), &state);
    assert_eq!(left().len(), 4);
    assert_eq!(stands("doc"), State::Runs);
    let mut elsewhere = wanted("caller", &named("doc"), &script);
    assert!(!approval.covers(&elsewhere));
    elsewhere.manner.of = Some(Thing::Doc(doc));
    assert!(approval.covers(&elsewhere));

    set_rest(home.home(), "caller", &named("entry"), Some(Rest::Paused)).unwrap();
    let trash = Op::DocTrash {
        id: doc,
        with: None,
    };
    tell(&mut state, trash);
    follow(home.home(), &state);
    follow(home.home(), &crate::State::default());
    assert_eq!(left().len(), 4);
    assert_eq!(stands("doc"), State::Away);
    assert_eq!(stands("entry"), State::Away);
    assert_eq!(stands("free"), State::Runs);
    let Kept::Here(now) = kept(home.home(), "caller", &named("doc")) else {
        panic!("it was lost in the trash");
    };
    assert_eq!(home.refused(&now), NotRun::Paused);

    tell(&mut state, Op::DocRestore { id: doc });
    follow(home.home(), &state);
    assert_eq!(stands("doc"), State::Runs);
    assert_eq!(stands("entry"), State::Paused);

    tell(&mut state, Op::DocDelete { id: doc });
    follow(home.home(), &state);
    assert_eq!(left(), ["free", "later"].map(named));
    assert_eq!(kept(home.home(), "caller", &named("doc")), Kept::Absent);
}

#[test]
fn a_script_of_a_folder_no_longer_given_stops_and_no_other_does() {
    let home = Home::new();
    let folder = tempfile::tempdir().unwrap();
    let (leaf, script) = pick("true", "exit 0");
    let named = |one: &str| leaf.replacen('s', one, 1);
    let mut one = wanted("caller", &named("in"), &script);
    one.place = Some(Place::of("archive", folder.path()).unwrap());
    let approval = home.approves(&one);
    home.approves(&wanted("caller", &named("free"), &script));
    set_rest(home.home(), "caller", &named("in"), Some(Rest::Paused)).unwrap();

    let at = |given: &Path| {
        let given = given.to_owned();
        places_left(home.home(), "caller", &|place, _| place.at == given).unwrap();
        standing(home.home(), "caller")
            .into_iter()
            .map(|one| one.state)
            .collect::<Vec<_>>()
    };
    assert_eq!(at(folder.path()), [State::Runs, State::Paused]);
    assert_eq!(at(home.home()), [State::Runs, State::PlaceTaken]);
    assert_eq!(at(folder.path()), [State::Runs, State::PlaceTaken]);
    let Kept::Here(now) = kept(home.home(), "caller", &approval.name) else {
        panic!("the yes went with its folder");
    };
    assert_eq!(home.refused(&now), NotRun::Place);
    for paused in [true, false] {
        assert_eq!(
            pause(home.home(), "caller", &approval.name, paused),
            Ok(false)
        );
    }
    off_all(home.home(), "caller", true).unwrap();
    off_all(home.home(), "caller", false).unwrap();
    assert_eq!(at(folder.path()), [State::Runs, State::PlaceTaken]);
}

#[test]
fn a_folder_of_a_distro_is_known_by_the_way_this_computer_reaches_it() {
    let place = Place {
        id: "far".into(),
        at: "/home/ana/notes".into(),
        real: "/srv/notes".into(),
        in_a_distro: true,
    };
    for (at, its) in [
        (r"\\wsl.localhost\Ubuntu\home\ana\notes", true),
        (r"\\?\UNC\wsl.localhost\Ubuntu\home\ana\notes", true),
        // Its distro is told by the id: the person may call it something else by now.
        (r"\\WSL$\renamed\home\ana\notes", true),
        (r"\\wsl.localhost\Ubuntu\srv\notes", false),
        ("/home/ana/notes", false),
    ] {
        assert_eq!(place.is_reached_at(Path::new(at)), its, "{at}");
    }
    let here = tempfile::tempdir().unwrap();
    let place = Place::of("near", here.path()).unwrap();
    assert!(!place.is_reached_at(here.path()));
}

#[test]
fn until_the_new_yes_is_written_the_earlier_copy_is_the_one_that_runs() {
    let home = Home::new();
    let first = home.approves(&saying("first"));
    let next = saying("second").script;
    let mut half_made = first.clone();
    half_made.print = crate::attach::printed(next.as_bytes());
    std::fs::write(copy(home.home(), &half_made), next).unwrap();

    assert_eq!(said(home.ready(&first).unwrap()), "first");

    let mut too_big = saying("second");
    too_big.script = " ".repeat(SCRIPT_AT_MOST + 1);
    assert_eq!(
        approve(home.home(), &too_big, jiff::Timestamp::now()),
        Err(Unfit::Script)
    );
    assert_eq!(said(home.ready(&first).unwrap()), "first");
}

#[test]
fn a_copy_changed_or_missing_on_disk_is_never_run() {
    let home = Home::new();
    let approval = home.approves(&saying("first"));
    std::fs::write(copy(home.home(), &approval), saying("other").script).unwrap();
    assert_eq!(home.refused(&approval), NotRun::Changed);

    std::fs::remove_file(copy(home.home(), &approval)).unwrap();
    assert_eq!(home.refused(&approval), NotRun::Changed);
}

#[test]
fn a_record_that_cannot_be_read_is_told_apart_from_none() {
    let home = Home::new();
    assert_eq!(kept(home.home(), "caller", "s.sh"), Kept::Absent);

    let approval = home.approves(&wanted("caller", "s.sh", "echo a\n"));
    let at = record(home.home(), "caller", "s.sh");
    let mut later: serde_json::Value = serde_json::to_value(&approval).unwrap();
    later["v"] = (VERSION + 1).into();
    let mut added: serde_json::Value = serde_json::to_value(&approval).unwrap();
    added["more"] = true.into();
    let mut elsewhere = approval.clone();
    elsewhere.owner = "other".into();
    for bytes in [
        b"not json".to_vec(),
        serde_json::to_vec(&later).unwrap(),
        serde_json::to_vec(&added).unwrap(),
        serde_json::to_vec(&elsewhere).unwrap(),
    ] {
        std::fs::write(&at, bytes).unwrap();
        assert_eq!(kept(home.home(), "caller", "s.sh"), Kept::Unread);
    }

    std::fs::remove_file(&at).unwrap();
    std::fs::create_dir(&at).unwrap();
    assert_eq!(kept(home.home(), "caller", "s.sh"), Kept::Unread);
}

fn in_a_place(home: &Home, at: &Path) -> Approval {
    let (name, script) = pick(": > ran", "New-Item -Name ran -ItemType File | Out-Null");
    let mut asked = wanted("caller", name, &script);
    asked.place = Some(Place::of("p1", at).unwrap());
    home.approves(&asked)
}

#[test]
fn a_place_that_is_gone_is_never_swapped_for_another_folder() {
    let home = Home::new();
    let base = tempfile::tempdir().unwrap();
    let at = base.path().join("work");
    std::fs::create_dir(&at).unwrap();
    let approval = in_a_place(&home, &at);

    std::fs::remove_dir(&at).unwrap();

    assert_eq!(home.refused(&approval), NotRun::Place);
    assert!(!at.exists());
    std::fs::write(&at, "a file").unwrap();
    assert_eq!(home.refused(&approval), NotRun::Place);
}

#[test]
fn a_place_replaced_by_a_link_to_elsewhere_runs_nothing() {
    let home = Home::new();
    let base = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let at = base.path().join("work");
    std::fs::create_dir(&at).unwrap();
    let approval = in_a_place(&home, &at);
    std::fs::remove_dir(&at).unwrap();
    if !linked_folder(&at, elsewhere.path()) {
        return;
    }

    assert_eq!(home.refused(&approval), NotRun::Place);
    assert!(leaves(elsewhere.path()).is_empty());
}

#[test]
fn a_place_taken_back_runs_nothing_and_a_pause_says_it_is_paused() {
    let home = Home::new();
    let at = tempfile::tempdir().unwrap();
    let name = in_a_place(&home, at.path()).name;
    let resting = |rest| {
        assert!(set_rest(home.home(), "caller", &name, rest).unwrap());
        let Kept::Here(one) = kept(home.home(), "caller", &name) else {
            panic!("the yes is gone");
        };
        *one
    };

    let taken = resting(Some(Rest::PlaceTaken));
    assert_eq!(home.refused(&taken), NotRun::Place);
    let paused = resting(Some(Rest::Paused));
    assert_eq!(home.refused(&paused), NotRun::Paused);
    assert!(leaves(at.path()).is_empty());

    let again = resting(None);
    let (ran, _) = read(home.ready(&again).unwrap(), 64);
    assert_eq!(ran.code, Some(0), "{ran:?}");
    assert_eq!(leaves(at.path()), ["ran"]);
}

#[test]
fn a_key_names_a_plain_owner_and_a_plain_file_and_nothing_else() {
    assert_eq!(named("caller:s.sh"), Some(("caller", "s.sh")));
    assert_eq!(
        named("my-plugin2:pre-commit.ps1"),
        Some(("my-plugin2", "pre-commit.ps1"))
    );
    for key in [
        "caller",
        "caller:",
        ":s.sh",
        "caller:../s.sh",
        "caller:a/s.sh",
        "caller:a\\s.sh",
        "caller:..\\s.sh",
        "caller:..",
        "..:s.sh",
        "../caller:s.sh",
        "Caller:s.sh",
        "caller:S.sh",
        "ca ller:s.sh",
        "caller:s .sh",
        " caller:s.sh",
        "con:s.sh",
        "caller:con.ps1",
        "caller:nul.sh",
        "lpt1:s.sh",
        "-caller:s.sh",
        "caller:-s.sh",
        "caller:.s.sh",
        "caller:s.exe",
        "caller:s",
        "caller:b:s.sh",
        "caller:s.sh:stream",
        "c:\\x:s.sh",
    ] {
        assert_eq!(named(key), None, "{key}");
    }
}

#[test]
fn forgetting_leaves_nothing_of_it_and_touches_no_one_else() {
    let home = Home::new();
    home.approves(&wanted("caller", "s.sh", "echo a\n"));
    home.approves(&wanted("caller", "t.sh", "echo b\n"));
    home.approves(&wanted("other", "s.sh", "echo c\n"));
    let others = leaves(&folder(home.home(), "other"));
    let kept_beside: Vec<String> = leaves(&folder(home.home(), "caller"))
        .into_iter()
        .filter(|one| one.starts_with("t.sh"))
        .collect();

    assert!(forget(home.home(), "caller", "s.sh").unwrap());

    assert_eq!(leaves(&folder(home.home(), "caller")), kept_beside);
    assert_eq!(leaves(&folder(home.home(), "other")), others);

    assert!(forget_all(home.home(), "caller").unwrap());

    assert!(!folder(home.home(), "caller").exists());
    assert_eq!(leaves(&folder(home.home(), "other")), others);
    assert!(!forget(home.home(), "caller", "s.sh").unwrap());
    assert!(!forget_all(home.home(), "caller").unwrap());
    assert!(!forget_all(home.home(), "..").unwrap());
    assert_eq!(leaves(&folder(home.home(), "other")), others);
}

#[test]
fn a_script_stands_in_a_folder_of_its_own_which_is_gone_afterwards() {
    let home = Home::new();
    let place = tempfile::tempdir().unwrap();
    let (name, script) = pick(
        ": > ran; ls \"$(dirname \"$0\")\"",
        "New-Item -Name ran -ItemType File | Out-Null; [Console]::Out.Write((Get-ChildItem $PSScriptRoot).Name)",
    );
    let mut asked = wanted("caller", name, &script);
    asked.place = Some(Place::of("p1", place.path()).unwrap());
    let ready = home.ready(&home.approves(&asked)).unwrap();
    let Way::Here { room, .. } = &ready.way else {
        panic!("it runs here");
    };
    let room: PathBuf = room.0.clone();
    assert!(room.starts_with(home.cache.path()));

    assert_eq!(said(ready).trim(), name);
    assert_eq!(leaves(place.path()), ["ran"]);
    assert!(!room.exists());
}

#[test]
fn with_no_place_a_script_runs_in_its_own_folder() {
    let home = Home::new();
    let (name, script) = pick("ls", "[Console]::Out.Write((Get-ChildItem).Name)");
    let ready = home
        .ready(&home.approves(&wanted("caller", name, &script)))
        .unwrap();

    assert_eq!(said(ready).trim(), name);
}

#[test]
fn what_a_script_wrote_comes_back_with_its_code_and_whether_it_was_cut() {
    let home = Home::new();
    let (name, script) = pick(
        "printf 0123456789; printf oops >&2; exit 7",
        "[Console]::Out.Write('0123456789'); [Console]::Error.Write('oops'); exit 7",
    );
    let approval = home.approves(&wanted("caller", name, &script));

    let (ran, output) = read(home.ready(&approval).unwrap(), 10);
    assert_eq!(ran.code, Some(7));
    assert_eq!(ran.said, "oops");
    assert_eq!(output.bytes, b"0123456789");
    assert!(!output.more);

    let (_, cut) = read(home.ready(&approval).unwrap(), 4);
    assert_eq!(cut.bytes, b"0123");
    assert!(cut.more);
}

#[test]
fn a_folder_left_by_a_killed_run_goes_with_a_later_run_and_one_in_use_stays() {
    let rooms = tempfile::tempdir().unwrap();
    let folder = rooms.path().join("one");
    std::fs::create_dir(&folder).unwrap();
    let made = std::fs::metadata(&folder).unwrap().modified().unwrap();

    swept(rooms.path(), made + Duration::from_secs(30));
    swept(rooms.path(), made - Duration::from_secs(3600));
    assert!(folder.exists());

    swept(rooms.path(), made + Duration::from_secs(3600));
    assert!(!folder.exists());
}

fn one_line(name: &str, vars: &[(&str, &str)]) -> Line {
    let vars = vars
        .iter()
        .map(|(name, said)| ((*name).into(), (*said).into()));
    Line {
        name: name.to_string(),
        vars: vars.collect(),
        answers: Vec::new(),
        about: None,
    }
}

#[test]
fn each_line_of_a_yes_has_its_own_variables_and_a_line_it_has_not_is_none_of_it() {
    let home = Home::new();
    let (name, script) = pick(
        "printf \"$APP_LINE\"",
        "[Console]::Out.Write($env:APP_LINE)",
    );
    let mut asked = wanted("caller", name, &script);
    asked.manner.lines = vec![
        one_line("one", &[("APP_LINE", "first")]),
        one_line("two", &[("APP_LINE", "second")]),
    ];
    let approval = home.approves(&asked);

    assert_eq!(
        said(home.ready_by(&approval, Some("one")).unwrap()),
        "first"
    );
    assert_eq!(
        said(home.ready_by(&approval, Some("two")).unwrap()),
        "second"
    );
    assert_eq!(approval.line(None), None);
    assert_eq!(approval.line(Some("three")), None);
    let key = approval.key();
    assert_eq!(
        approval.keys(),
        [format!("{key}:one"), format!("{key}:two")]
    );
    assert_eq!(
        called(&approval.keys()[1]),
        Some(("caller", name, Some("two")))
    );

    asked.manner.lines.pop();
    assert!(!approval.covers(&asked));
}

#[test]
fn a_yes_with_nothing_of_this_is_kept_as_it_was_and_one_that_does_not_fit_is_refused() {
    let home = Home::new();
    let approval = home.approves(&saying("a"));
    let kept = std::fs::read_to_string(record(home.home(), "caller", &approval.name)).unwrap();
    assert!(!kept.contains("manner"), "{kept}");
    assert_eq!(called("caller:s.sh"), Some(("caller", "s.sh", None)));
    for key in [
        "caller:s.sh:",
        "caller:s.sh:A",
        "caller:s.sh:a:b",
        "caller:b:s.sh",
    ] {
        assert_eq!(called(key), None, "{key}");
    }

    let at = tempfile::tempdir().unwrap();
    let mut both = saying("a");
    both.place = Some(Place::of("p1", at.path()).unwrap());
    both.manner.where_called = true;
    let now = jiff::Timestamp::now();
    assert_eq!(approve(home.home(), &both, now), Err(Unfit::Manner));
}
