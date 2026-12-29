use std::path::{Path, PathBuf};
use std::time::Instant;

use tisty_platform::{Current, Facts, Tether};

use super::*;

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
        ready(self.home(), self.cache.path(), approval)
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
