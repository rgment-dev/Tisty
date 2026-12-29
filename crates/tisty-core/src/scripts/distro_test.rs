use std::io::Write;
use std::process::{Child, Stdio};

use super::*;
use crate::scripts::{Unfit, Wanted, approve, ready};

const ID: &str = "0a1b2c3d-0000-4000-8000-000000000001";

fn ubuntu() -> Distro {
    Distro {
        id: ID.to_string(),
        name: "Ubuntu-26.04".to_string(),
        user: "x".to_string(),
    }
}

fn wanted(distro: Option<Distro>, place: Option<Place>) -> Wanted {
    Wanted {
        owner: "caller".to_string(),
        name: "s.sh".to_string(),
        script: "exit 0\n".to_string(),
        place,
        distro,
        seconds: 30,
        manner: Default::default(),
    }
}

fn inner_place(at: &str) -> Place {
    Place {
        id: "p1".to_string(),
        at: at.into(),
        real: at.into(),
        in_a_distro: true,
    }
}

#[test]
fn a_folder_of_the_distro_is_known_by_either_way_of_writing_it_and_no_other_is() {
    let inner = |at: &str| ubuntu().inner(Path::new(at));

    for (at, there) in [
        ("/home/x/a b", "/home/x/a b"),
        (r"\\wsl.localhost\Ubuntu-26.04\home\x", "/home/x"),
        (r"\\wsl$\ubuntu-26.04\srv\work", "/srv/work"),
        (r"\\WSL.LOCALHOST\Ubuntu-26.04\home", "/home"),
    ] {
        assert_eq!(inner(at).as_deref(), Some(there), "{at}");
    }
    for at in [
        "",
        "home/x",
        r"C:\Users\x",
        r"\\wsl.localhost\Debian\home\x",
        r"\\wsl.localhost\Ubuntu-26.04",
        r"\\server\Ubuntu-26.04\home",
        "/home/x\n/etc",
    ] {
        assert_eq!(inner(at), None, "{at:?}");
    }
}

#[test]
fn a_distro_is_named_by_its_own_id_and_a_user_of_its_own() {
    assert!(ubuntu().fits());
    let changed = |change: &dyn Fn(&mut Distro)| {
        let mut one = ubuntu();
        change(&mut one);
        one.fits()
    };
    assert!(!changed(&|one| one.id = String::new()));
    assert!(!changed(&|one| one.id = format!("{{{ID}}}")));
    assert!(!changed(&|one| one.id = r"..\..\Run".into()));
    assert!(!changed(&|one| one.name = String::new()));
    assert!(!changed(&|one| one.name = r"Ubuntu\..\Debian".into()));
    for user in ["", "-u", "a b", "a\nb"] {
        assert!(!changed(&|one| one.user = user.into()), "{user:?}");
    }
}

#[test]
fn a_yes_covers_the_distro_it_was_given_for_whatever_it_is_called_now() {
    let home = tempfile::tempdir().unwrap();
    let asked = wanted(Some(ubuntu()), None);
    let approval = approve(home.path(), &asked, jiff::Timestamp::now()).unwrap();

    let mut renamed = ubuntu();
    renamed.name = "Mine".to_string();
    assert!(approval.covers(&wanted(Some(renamed), None)));
    assert!(!approval.covers(&wanted(None, None)));
    let mut another = ubuntu();
    another.id = ID.replace('1', "2");
    assert!(!approval.covers(&wanted(Some(another), None)));
    let mut root = ubuntu();
    root.user = "root".to_string();
    assert!(!approval.covers(&wanted(Some(root), None)));
}

#[test]
fn a_place_and_a_script_are_both_in_the_distro_or_both_out_of_it() {
    let home = tempfile::tempdir().unwrap();
    let here = Place::of("p1", home.path()).unwrap();
    let approved = |distro, place| {
        approve(home.path(), &wanted(distro, place), jiff::Timestamp::now()).map(|_| ())
    };

    assert_eq!(approved(Some(ubuntu()), Some(inner_place("/srv"))), Ok(()));
    assert_eq!(approved(None, Some(here.clone())), Ok(()));
    assert_eq!(approved(Some(ubuntu()), Some(here)), Err(Unfit::Place));
    assert_eq!(approved(None, Some(inner_place("/srv"))), Err(Unfit::Place));
    let mut nameless = ubuntu();
    nameless.name = String::new();
    assert_eq!(approved(Some(nameless), None), Err(Unfit::Distro));
}

#[test]
fn a_distro_that_is_not_on_this_computer_runs_nothing_here_instead() {
    let home = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();
    let asked = wanted(Some(ubuntu()), None);
    let approval = approve(home.path(), &asked, jiff::Timestamp::now()).unwrap();

    let why = ready(
        home.path(),
        cache.path(),
        &approval,
        &approval.line(None).unwrap(),
    )
    .map(|_| ());

    assert_eq!(why, Err(NotRun::Distro));
    assert!(!cache.path().join("script-runs").exists());
    assert!(Place::within("p1", &ubuntu(), Path::new("/srv")).is_err());
}

fn told(words: &[&str], timed_out: bool) -> Result<Option<i32>, NotRun> {
    let told = Told::default();
    for word in words {
        told.0.words.lock().unwrap().push((*word).to_string());
    }
    let ran = Ran {
        code: Some(7),
        said: String::new(),
        said_more: false,
        timed_out,
        took: Duration::ZERO,
    };
    told.answered(ran).map(|ran| ran.code)
}

#[test]
fn only_a_script_that_was_seen_to_end_answers_for_itself() {
    for (words, answer) in [
        (&["ran", "done 3"][..], Ok(Some(3))),
        (&["ran"], Ok(None)),
        (&["place"], Err(NotRun::Place)),
        (&["interpreter"], Err(NotRun::NoInterpreter)),
        (&[], Err(NotRun::Distro)),
    ] {
        assert_eq!(told(words, false), answer, "{words:?}");
    }
    assert_eq!(told(&["ran", "done 3"], true), Ok(Some(3)));
    assert_eq!(told(&[], true), Err(NotRun::Distro));
}

const MARK: &str = "MARK";

fn heard(chunks: &[&[u8]]) -> (Vec<u8>, Vec<String>) {
    let (to, told) = (crate::processes::Sink::of(1 << 20), Told::default());
    let mut marked = Marked::on(Box::new(to.clone()), MARK, told.clone());
    for chunk in chunks {
        marked.write_all(chunk).unwrap();
    }
    drop(marked);
    let words = told.0.words.lock().unwrap().clone();
    (to.told().bytes, words)
}

#[test]
fn the_shells_words_never_reach_the_caller_however_they_come() {
    let all = b"a\0b\0MARK ran\nerr\0MARK ended\n\0MAR";
    for cut in 0..all.len() {
        let (out, words) = heard(&[&all[..cut], &all[cut..]]);
        assert_eq!(out, b"a\0berr\0MAR", "{cut}");
        assert_eq!(words, ["ran", "ended"], "{cut}");
    }
}

#[test]
fn a_script_that_feigns_a_word_with_no_end_is_handed_on_and_not_kept() {
    let (to, told) = (crate::processes::Sink::of(1 << 20), Told::default());
    let mut marked = Marked::on(Box::new(to.clone()), MARK, told.clone());
    let feigned = [b"\0MARK ".as_slice(), &[b'x'; 5000]].concat();

    marked.write_all(&feigned).unwrap();

    assert!(marked.held.len() <= LONGEST_WORD);
    drop(marked);
    assert_eq!(to.told().bytes, feigned);
    assert!(told.0.words.lock().unwrap().is_empty());
}

#[test]
fn only_an_ended_script_whose_output_brings_nothing_more_is_left() {
    let told = Told::default();
    let long_ago = Instant::now() - 2 * processes::SILENT_AT_MOST;
    let silent = || *told.0.last.lock().unwrap() = long_ago;
    silent();
    assert!(!told.left_silent(), "it goes on running");

    told.0.words.lock().unwrap().push("done 0".to_string());
    assert!(told.left_silent());

    let mut output = Followed {
        to: Box::new(Vec::new()),
        told: told.clone(),
    };
    output.write_all(b"more").unwrap();
    assert!(!told.left_silent(), "something came");

    silent();
    told.0.handing.store(true, Ordering::SeqCst);
    assert!(!told.left_silent(), "its caller is still reading");
}

struct Unread(std::sync::mpsc::Receiver<()>);

impl Write for Unread {
    fn write(&mut self, chunk: &[u8]) -> std::io::Result<usize> {
        let _ = self.0.recv();
        Ok(chunk.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_caller_that_reads_no_errors_still_gets_the_scripts_own_code() {
    let (reads, unread) = std::sync::mpsc::channel();
    let shared = Told::default();
    let mut marked = Marked::on(Box::new(Unread(unread)), MARK, shared.clone());
    let writing = std::thread::spawn(move || {
        marked.write_all(b"\0MARK ran\nerr\0MARK ended\n").unwrap();
    });
    let began = Instant::now();
    while !shared.0.stuck.load(Ordering::SeqCst) {
        assert!(began.elapsed() < Duration::from_secs(10));
        std::thread::yield_now();
    }

    let ran = Ran {
        code: Some(5),
        said: String::new(),
        said_more: false,
        timed_out: false,
        took: Duration::ZERO,
    };
    assert_eq!(shared.answered(ran).map(|ran| ran.code), Ok(Some(5)));
    drop(reads);
    writing.join().unwrap();
}

struct Lab {
    room: tempfile::TempDir,
}

struct Ended {
    output: Vec<u8>,
    errors: Vec<u8>,
    words: Vec<String>,
    code: Option<i32>,
}

impl Lab {
    // The shell runs in Linux alone, so it is tried wherever there is what it needs.
    fn new() -> Option<Self> {
        let able =
            Path::new("/proc/self/stat").is_file() && tisty_platform::on_path("setsid").is_some();
        able.then(|| Self {
            room: tempfile::tempdir().unwrap(),
        })
    }

    fn at(&self, name: &str) -> std::path::PathBuf {
        self.room.path().join(name)
    }

    fn holding(&self, place: &str, program: &str, script: &str) -> Child {
        self.holding_all_but(0, place, program, script)
    }

    fn holding_all_but(&self, less: usize, place: &str, program: &str, script: &str) -> Child {
        let mut child = Command::new("/bin/sh")
            .args(["-c", HOLDING, "sh", MARK, &script.len().to_string()])
            .args([&STALE_MINUTES.to_string(), "s.sh", place, program])
            .env("ROOM", self.room.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let into = child.stdin.as_mut().unwrap();
        into.write_all(&script.as_bytes()[..script.len() - less])
            .unwrap();
        child
    }

    fn appears(&self, name: &str) -> bool {
        (0..200).any(|_| {
            std::thread::sleep(Duration::from_millis(25));
            self.at(name).exists()
        })
    }

    fn still_there(&self) -> bool {
        std::fs::write(self.at("asked"), "").unwrap();
        (0..60).any(|_| {
            std::thread::sleep(Duration::from_millis(25));
            self.at("alive").exists()
        })
    }
}

fn ended(child: Child) -> Ended {
    let out = child.wait_with_output().unwrap();
    let (errors, words) = heard(&[&out.stderr]);
    Ended {
        output: out.stdout,
        errors,
        words,
        code: out.status.code(),
    }
}

const WATCHING: &str = "( trap : HUP; while [ ! -e \"$ROOM/asked\" ]; do sleep 0.05; done; : > \"$ROOM/alive\" ) \
    </dev/null >/dev/null 2>&1 &\n: > \"$ROOM/begun\"\n";

#[test]
fn what_goes_in_and_out_passes_through_the_shell_with_the_scripts_own_code() {
    let Some(lab) = Lab::new() else {
        return;
    };
    let script = "cat; printf no >&2; printf '%s' \"${0%/*}\" > \"$ROOM/was\"; exit 7\n";
    let mut child = lab.holding("", "bash", script);
    let into = child.stdin.as_mut().unwrap();
    into.write_all(b"a\r\n\xff b").unwrap();

    let out = ended(child);

    assert_eq!(out.output, b"a\r\n\xff b");
    assert_eq!(out.errors, b"no");
    assert_eq!(out.code, Some(7));
    assert_eq!(out.words, ["ran", "done 7"]);
    let was = std::fs::read_to_string(lab.at("was")).unwrap();
    assert!(was.starts_with("/tmp/tisty-script."), "{was}");
    assert!(!Path::new(&was).exists());
}

#[test]
fn a_script_hears_an_interruption_and_so_does_what_it_starts() {
    let Some(lab) = Lab::new() else {
        return;
    };
    let script = "trap 'echo heard' INT\nkill -INT $$\nbash -c 'kill -INT $$; echo deaf'\nexit 4\n";
    let out = ended(lab.holding("", "bash", script));

    assert_eq!(String::from_utf8_lossy(&out.output), "heard\n");
    assert_eq!(out.code, Some(4));
}

#[test]
fn a_script_that_comes_cut_short_does_not_run() {
    let Some(lab) = Lab::new() else {
        return;
    };
    let out = ended(lab.holding_all_but(8, "", "bash", ": > \"$ROOM/ran\"\nexit 0 # end\n"));

    assert!(!lab.at("ran").exists());
    assert!(out.words.is_empty());
    assert_eq!(out.code, Some(1));
}

#[test]
fn a_script_that_clears_its_own_folder_still_answers() {
    let Some(lab) = Lab::new() else {
        return;
    };
    let out = ended(lab.holding("", "bash", "rm -rf \"${0%/*}\"; exit 3\n"));

    assert_eq!((out.code, out.words.len()), (Some(3), 2));
}

#[test]
fn a_script_that_ends_takes_what_it_started_along_whatever_group_it_is_in() {
    let Some(lab) = Lab::new() else {
        return;
    };
    let grouped = format!("set -m\n{WATCHING}exit 0\n");
    for script in [format!("{WATCHING}exit 0\n"), grouped] {
        assert_eq!(ended(lab.holding("", "bash", &script)).code, Some(0));

        assert!(lab.at("begun").exists());
        assert!(!lab.still_there(), "{script}");
        std::fs::remove_file(lab.at("asked")).unwrap();
        std::fs::remove_file(lab.at("begun")).unwrap();
    }
}

#[test]
fn what_it_leaves_ends_whatever_it_is_called_and_a_folder_it_locked_goes_too() {
    let Some(lab) = Lab::new() else {
        return;
    };
    let script = "cp /bin/sh \"$ROOM/a\nb\"\n\"$ROOM/a\nb\" -c '\
        while [ ! -e \"$ROOM/asked\" ]; do sleep 0.05; done; : > \"$ROOM/alive\"' </dev/null >/dev/null 2>&1 &\n\
        cd \"${0%/*}\"; pwd > \"$ROOM/was\"; chmod 555 .\n";
    let out = ended(lab.holding("", "bash", script));

    assert_eq!((out.code, out.errors.as_slice()), (Some(0), &b""[..]));
    let was = std::fs::read_to_string(lab.at("was")).unwrap();
    assert!(!Path::new(was.trim()).exists());
    assert!(!lab.still_there());
}

#[test]
fn what_a_script_writes_through_another_program_comes_whole() {
    let Some(lab) = Lab::new() else {
        return;
    };
    let script = "exec > >(sleep 2; sed s/x/y/)\necho x\nexit 3\n";
    let out = ended(lab.holding("", "bash", script));

    assert_eq!((out.output, out.code), (b"y\n".to_vec(), Some(3)));
}

#[test]
fn what_does_not_hold_the_output_is_not_waited_for() {
    let Some(lab) = Lab::new() else {
        return;
    };
    let began = Instant::now();
    let script = "echo x\nsleep 60 >/dev/null 2>&1 &\nexit 3\n";
    let out = ended(lab.holding("", "bash", script));

    assert_eq!((out.output, out.code), (b"x\n".to_vec(), Some(3)));
    assert!(began.elapsed() < Duration::from_secs(4));
}

#[test]
fn a_shell_that_is_hung_up_on_takes_the_script_and_what_it_started_along() {
    let Some(lab) = Lab::new() else {
        return;
    };
    let script = format!("set -m\n{WATCHING}trap : HUP\nsleep 40\n");
    let mut child = lab.holding("", "bash", &script);
    assert!(lab.appears("begun"));

    let hung = Command::new("/bin/sh")
        .args(["-c", "kill -s HUP \"$1\"", "sh", &child.id().to_string()])
        .status()
        .unwrap();

    assert!(hung.success());
    child.wait().unwrap();
    assert!(!lab.still_there());
}

#[test]
fn a_place_that_leads_elsewhere_or_a_missing_interpreter_is_told_and_nothing_runs() {
    let Some(lab) = Lab::new() else {
        return;
    };
    let words = |place: &str, program: &str| {
        let out = ended(lab.holding(place, program, ": > \"$ROOM/ran\"\n"));
        assert_eq!(out.code, Some(1));
        out.words
    };
    let real = std::fs::canonicalize(lab.room.path()).unwrap();
    let (work, link) = (real.join("work"), real.join("link"));
    std::fs::create_dir(&work).unwrap();
    let linked = Command::new("ln").arg("-s").arg(&work).arg(&link).status();
    assert!(linked.unwrap().success());

    assert_eq!(words(&link.to_string_lossy(), "bash"), ["place"]);
    assert_eq!(words("/nothing/here", "bash"), ["place"]);
    assert_eq!(words("", "no-such-program"), ["interpreter"]);
    assert!(!lab.at("ran").exists());

    let out = ended(lab.holding(&work.to_string_lossy(), "bash", ": > made\n"));
    assert_eq!(out.code, Some(0));
    assert!(work.join("made").exists());
}
