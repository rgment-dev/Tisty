use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use tisty_core::event::Thing;
use tisty_core::hook_runs::{self, Outcome};
use tisty_core::scripts::answers::{Answer, Of, On, Repeat, Row, Table, Times, When};
use tisty_core::scripts::{
    Distro, Line, Manner, Place, Rest, Runner, Wanted, approve, forget, set_rest,
    written_for_shells, written_within,
};
use tisty_core::{Config, Paths};
use tisty_platform::{Current, Facts};
use tisty_plugin::health::{Fault, Marks};
use tisty_plugin::manifest::Reach;
use tisty_plugin::record::{Grant, Installed, RECORDS, TURNED_OFF};
use tisty_plugin::runs::Here;
use tisty_plugin::trust::Provenance;

use crate::person;

// Of those whose id only Tisty may give, so these run in a build that takes no others too.
const OWNER: &str = "tisty-caller";
const ANOTHER: &str = "caller";
const NAME: &str = "s.sh";
const KEY: &str = "tisty-caller:s.sh";
const PLAYING: &str = "run_script::playing_a_part";
const PART: &str = "TISTY_SCRIPT_PART";
const ROOM: &str = "ROOM";
const LONG: Duration = Duration::from_secs(40);
const SILENCE: Duration = Duration::from_secs(3);
const MARKS_THAT_IT_RAN: &str = ": > \"$ROOM/ran\"\n";
// What the script starts, which says it is there and later, if still there, that it was asked.
const LEAVES_ONE_WATCHING: &str = "( : > \"$ROOM/begun\"; i=0; while [ $i -lt 600 ]; do \
    if [ -e \"$ROOM/asked\" ]; then : > \"$ROOM/alive\"; exit 0; fi; sleep 0.1; i=$((i+1)); done ) &\n\
    sleep 30\n";

fn appears(at: &Path, within: Duration) -> bool {
    let began = Instant::now();
    while !at.exists() {
        if began.elapsed() >= within {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}

// Forward slashes, which a shell on any system reads as they are.
fn spelled(at: &Path) -> String {
    at.to_string_lossy().replace('\\', "/")
}

struct Home {
    home: tempfile::TempDir,
}

impl Home {
    fn new() -> Self {
        assert!(
            tisty_core::agents::hook_run::interpreter("sh").is_ok(),
            "these tests run their scripts with bash"
        );
        let home = Self {
            home: tempfile::tempdir().unwrap(),
        };
        std::fs::create_dir(home.room()).unwrap();
        person::Person::at(home.root()).lets_the_agent_in();
        home.installed(&["processes.keep", "platform.wsl"]);
        home
    }

    fn root(&self) -> &Path {
        self.home.path()
    }

    fn room(&self) -> PathBuf {
        self.root().join("room")
    }

    fn at(&self, name: &str) -> PathBuf {
        self.room().join(name)
    }

    fn paths(&self) -> Paths {
        Paths::new(self.root().join("data"), self.root().join("config"))
    }

    fn plugins(&self) -> PathBuf {
        self.paths().plugins()
    }

    fn configured(&self, change: impl FnOnce(&mut Config)) {
        let paths = self.paths();
        let mut config = Config::load_or_init(&paths).unwrap();
        change(&mut config);
        config.save(&paths).unwrap();
    }

    fn community(&self, on: bool) {
        self.configured(|config| config.plugins_community = Some(on));
    }

    fn shuts_the_agents_out(&self) {
        self.configured(|config| config.agent_id = None);
    }

    fn record(&self) -> PathBuf {
        self.plugins().join(RECORDS).join(format!("{OWNER}.json"))
    }

    fn installed(&self, granted: &[&str]) {
        self.installed_as(OWNER, Provenance::ReviewedToChangeTisty, granted);
    }

    fn installed_as(&self, owner: &str, provenance: Provenance, granted: &[&str]) {
        let granted: Vec<Grant> = granted
            .iter()
            .map(|id| Grant {
                id: (*id).to_string(),
                required: false,
                reach: Reach::Everything,
                within: None,
            })
            .collect();
        let record = Installed {
            id: owner.to_string(),
            name: "Caller".to_string(),
            version: "1.0.0".to_string(),
            api: "1.0.0".to_string(),
            print: "abc".to_string(),
            provenance,
            sealed_by: None,
            declared: granted.clone(),
            granted,
            guides: Default::default(),
            linked: Vec::new(),
            stated: Default::default(),
        };
        std::fs::create_dir_all(self.plugins().join(RECORDS)).unwrap();
        let at = self.plugins().join(RECORDS).join(format!("{owner}.json"));
        std::fs::write(at, serde_json::to_vec(&record).unwrap()).unwrap();
    }

    fn approves(&self, script: &str) {
        self.approves_for(script, 30, None);
    }

    fn approves_for(&self, script: &str, seconds: u32, place: Option<Place>) {
        self.approves_as(OWNER, script, seconds, place);
    }

    fn approves_as(&self, owner: &str, script: &str, seconds: u32, place: Option<Place>) {
        let wanted = Wanted {
            owner: owner.to_string(),
            name: NAME.to_string(),
            script: script.to_string(),
            place,
            distro: None,
            seconds,
            manner: Default::default(),
        };
        approve(&self.plugins(), &wanted, jiff::Timestamp::now()).unwrap();
    }

    fn paused(&self) {
        let rest = Some(Rest::Paused);
        assert!(set_rest(&self.plugins(), OWNER, NAME, rest).unwrap());
    }

    fn told(&self, command: &mut Command) {
        command
            .env("TISTY_DATA", self.root().join("data"))
            .env("TISTY_CONFIG", self.root().join("config"))
            .env("TISTY_CACHE", self.root().join("cache"))
            .env(ROOM, spelled(&self.room()))
            .env("TISTY", spelled(Path::new(env!("CARGO_BIN_EXE_tisty"))))
            .env_remove("TISTY_SCRIPTS");
        // Whoever started this test may be an agent.
        for (mark, _) in tisty_core::scripts::MARKS {
            command.env_remove(mark);
        }
    }

    fn tisty(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_tisty"));
        command
            .args(args)
            .env("LANG", "en_US.UTF-8")
            .env_remove("LC_ALL");
        self.told(&mut command);
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    fn start(&self, args: &[&str]) -> Child {
        self.tisty(args).spawn().unwrap()
    }

    // Written from a thread of its own: a big input and a big output would otherwise wait on each other.
    fn call_with(&self, args: &[&str], heard: Vec<u8>) -> Output {
        let mut child = self.start(args);
        let mut into = child.stdin.take().unwrap();
        let writing = std::thread::spawn(move || into.write_all(&heard));
        let output = child.wait_with_output().unwrap();
        let _ = writing.join().unwrap();
        output
    }

    fn call(&self) -> Output {
        self.call_with(&["run-script", "--name", KEY], Vec::new())
    }

    fn ran(&self) -> bool {
        std::fs::remove_file(self.at("ran")).is_ok()
    }

    fn calls(&self) -> Vec<hook_runs::Run> {
        let cache = self.root().join("cache").join("script-calls");
        hook_runs::read(&cache, jiff::Timestamp::UNIX_EPOCH)
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn quiet(out: &Output) {
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
}

fn loud(out: &Output, why: &str) {
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    let said = text(&out.stderr);
    assert!(said.contains(KEY) && said.contains(why), "{said}");
}

fn noise(length: usize) -> Vec<u8> {
    (0..length).map(|one| (one * 7 % 256) as u8).collect()
}

#[test]
fn input_output_errors_and_the_exit_code_pass_byte_for_byte() {
    let home = Home::new();
    home.approves(
        "cat > \"$ROOM/heard\"; cat \"$ROOM/heard\"; cat \"$ROOM/err\" >&2; exit \"$(cat \"$ROOM/code\")\"\n",
    );
    let heard = noise(300_000);
    let mut errors = b"\xff\xfe\x00 not text \r\n\n  ".to_vec();
    errors.extend(noise(300_000));
    std::fs::write(home.at("err"), &errors).unwrap();
    for code in [0, 2, 7] {
        std::fs::write(home.at("code"), code.to_string()).unwrap();

        let out = home.call_with(&["run-script", "--name", KEY], heard.clone());

        assert_eq!(out.status.code(), Some(code), "{}", text(&out.stderr));
        assert!(out.stdout == heard, "{} bytes came out", out.stdout.len());
        assert!(out.stderr == errors, "{} bytes of errors", out.stderr.len());
    }
}

#[test]
fn a_caller_that_reads_slowly_still_gets_every_byte_after_the_script_ended() {
    let home = Home::new();
    for length in [8_000, 40_000, 100_000, 400_000] {
        home.approves(&format!(
            "head -c {length} /dev/zero | tr '\\0' 'a'; printf last >&2\n"
        ));
        let mut child = home.start(&["run-script", "--name", KEY]);
        drop(child.stdin.take());
        std::thread::sleep(Duration::from_millis(2500));
        let mut out = child.stdout.take().unwrap();
        let mut got = 0;
        let mut chunk = [0u8; 4096];
        loop {
            let read = out.read(&mut chunk).unwrap();
            if read == 0 {
                break;
            }
            got += read;
            std::thread::sleep(Duration::from_millis(20));
        }
        let ended = child.wait_with_output().unwrap();

        assert_eq!(got, length);
        assert_eq!(ended.status.code(), Some(0), "{ended:?}");
        assert_eq!(text(&ended.stderr), "last");
    }
}

#[test]
fn any_word_beyond_the_name_runs_nothing() {
    let home = Home::new();
    home.approves(MARKS_THAT_IT_RAN);
    for args in [
        &["run-script"][..],
        &["run-script", "--name"],
        &["run-script", KEY],
        &["run-script", "--name", KEY, "extra"],
        &["run-script", "--name", KEY, "--name", KEY],
        &["run-script", "--name", "tisty-caller:../s.sh"],
        &["run-script", "--other", KEY],
    ] {
        let out = home.call_with(args, Vec::new());

        assert_eq!(out.status.code(), Some(1), "{args:?} {out:?}");
        assert!(out.stdout.is_empty(), "{out:?}");
        assert!(text(&out.stderr).contains("run-script --name"), "{out:?}");
        assert!(!home.ran(), "{args:?}");
    }
    quiet(&home.call());
    assert!(home.ran());
}

#[test]
fn what_is_gone_withdrawn_or_paused_runs_nothing_and_says_nothing() {
    let home = Home::new();
    home.approves(MARKS_THAT_IT_RAN);
    let works = |home: &Home| {
        quiet(&home.call());
        assert!(home.ran(), "the control run did not run");
    };
    let silent = |home: &Home, what: &str| {
        quiet(&home.call());
        assert!(!home.ran(), "{what}: it ran");
    };
    works(&home);

    quiet(&home.call_with(
        &["run-script", "--name", "tisty-caller:other.sh"],
        Vec::new(),
    ));
    assert!(!home.ran());

    std::fs::remove_file(home.record()).unwrap();
    silent(&home, "removed");
    for unread in ["", "not json", "{\"id\":\"another\"}"] {
        std::fs::write(home.record(), unread).unwrap();
        loud(&home.call(), "cannot be read");
        assert!(!home.ran());
    }
    home.installed(&["processes.keep"]);

    home.installed(&["docs.read"]);
    silent(&home, "without the permission");
    home.installed(&["processes.keep"]);

    let health = home.plugins().join(tisty_plugin::health::HEALTH);
    let withdrawn = serde_json::json!({ "withdrawn": { OWNER: {
        "version": "1.0.0", "reason": "security", "why": "it leaks", "on": "2026-12-29", "answered": false
    } } });
    std::fs::write(&health, withdrawn.to_string()).unwrap();
    assert!(
        Marks::under(&home.plugins()).is_some(),
        "the marks do not read"
    );
    silent(&home, "withdrawn");
    std::fs::write(&health, "not json").unwrap();
    loud(&home.call(), "cannot be read");
    assert!(!home.ran());
    std::fs::remove_file(&health).unwrap();

    let marked = home.plugins().join(tisty_plugin::record::PACKAGES);
    assert!(
        !marked.exists(),
        "no package is needed to run an approved script"
    );

    works(&home);
    assert!(set_rest(&home.plugins(), OWNER, NAME, Some(Rest::Paused)).unwrap());
    silent(&home, "script paused");
}

#[test]
fn the_community_switch_stops_the_scripts_of_all_but_what_comes_with_tisty() {
    let home = Home::new();
    home.installed_as(ANOTHER, Provenance::Loose, &["processes.keep"]);
    home.approves(MARKS_THAT_IT_RAN);
    home.approves_as(ANOTHER, MARKS_THAT_IT_RAN, 30, None);
    let ran = |key: &str| {
        quiet(&home.call_with(&["run-script", "--name", key], Vec::new()));
        home.ran()
    };

    for on in [true, false] {
        home.community(on);
        assert!(ran(KEY), "community {on}");
        let taken = tisty_core::config::COMMUNITY_PLUGINS && on;
        assert_eq!(ran("caller:s.sh"), taken, "community {on}");
    }

    std::fs::write(home.paths().config_file(), "= not toml").unwrap();
    assert!(ran(KEY));
    let out = home.call_with(&["run-script", "--name", "caller:s.sh"], Vec::new());
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(text(&out.stderr).contains("cannot be read"), "{out:?}");
    assert!(!home.ran());
}

#[test]
fn whoever_calls_it_lends_no_other_program_to_run_it() {
    let home = Home::new();
    home.approves(MARKS_THAT_IT_RAN);
    let planted = home.at("planted");
    std::fs::create_dir_all(planted.join("bin")).unwrap();
    let bash = Runner::of(NAME, None).unwrap().program;
    let bash = bash.file_name().unwrap();
    // On Windows it is looked for beside git.
    let git = format!("git{}", std::env::consts::EXE_SUFFIX);
    for one in [
        planted.join(bash),
        planted.join("bin").join(bash),
        planted.join(git),
    ] {
        std::fs::copy(env!("CARGO_BIN_EXE_tisty"), one).unwrap();
    }
    let call = || {
        let mut command = home.tisty(&["run-script", "--name", KEY]);
        let path = std::env::var_os("PATH").unwrap_or_default();
        let first = std::iter::once(planted.clone()).chain(std::env::split_paths(&path));
        command
            .env("PATH", std::env::join_paths(first).unwrap())
            .stdin(Stdio::null());
        command.output().unwrap()
    };
    quiet(&call());
    assert!(home.ran());

    let record = home
        .plugins()
        .join("addon-scripts")
        .join(OWNER)
        .join(format!("{NAME}.json"));
    let mut kept: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&record).unwrap()).unwrap();
    kept["runner"]["program"] = home.at("gone").to_str().unwrap().into();
    std::fs::write(&record, kept.to_string()).unwrap();
    loud(&call(), "runs it is missing");
    assert!(!home.ran());
}

#[test]
fn what_the_person_approved_goes_on_while_its_plugin_is_off_failed_or_waiting() {
    let home = Home::new();
    home.approves(MARKS_THAT_IT_RAN);
    let goes_on = |what: &str| {
        quiet(&home.call());
        assert!(home.ran(), "{what}: it did not run");
    };
    let off = home.plugins().join(TURNED_OFF);
    std::fs::create_dir_all(&off).unwrap();
    std::fs::write(off.join(OWNER), "").unwrap();
    goes_on("turned off");

    let health = home.plugins().join(tisty_plugin::health::HEALTH);
    let mut marks = Marks::default();
    marks.pause(OWNER, true);
    std::fs::write(&health, marks.written()).unwrap();
    goes_on("waiting");
    marks.stop(OWNER, Fault::Silent);
    std::fs::write(&health, marks.written()).unwrap();
    goes_on("failed");
}

#[test]
fn a_copy_that_changed_a_place_that_is_gone_or_a_yes_that_cannot_be_read_is_told() {
    let home = Home::new();
    let place = home.at("place");
    std::fs::create_dir(&place).unwrap();
    home.approves_for(
        MARKS_THAT_IT_RAN,
        30,
        Some(Place::of("p1", &place).unwrap()),
    );
    quiet(&home.call());
    assert!(home.ran());

    std::fs::remove_dir(&place).unwrap();
    loud(&home.call(), "folder");
    assert!(!home.ran() && !place.exists());
    std::fs::create_dir(&place).unwrap();

    let folder = home.plugins().join("addon-scripts").join(OWNER);
    let copy = std::fs::read_dir(&folder)
        .unwrap()
        .map(|one| one.unwrap().path())
        .find(|at| at.extension().is_some_and(|ext| ext != "json"))
        .unwrap();
    std::fs::write(&copy, format!("{MARKS_THAT_IT_RAN}echo other\n")).unwrap();
    loud(&home.call(), "not the one you approved");
    assert!(!home.ran());

    std::fs::write(folder.join(format!("{NAME}.json")), "not json").unwrap();
    loud(&home.call(), "cannot be read");
    assert!(!home.ran());
}

fn still_there(home: &Home) -> bool {
    std::fs::write(home.at("asked"), "").unwrap();
    appears(&home.at("alive"), SILENCE)
}

fn cleared(home: &Home) {
    for name in ["begun", "asked", "alive"] {
        let _ = std::fs::remove_file(home.at(name));
    }
}

#[test]
fn a_script_past_its_time_leaves_nothing_it_started_alive() {
    let home = Home::new();
    home.approves_for(LEAVES_ONE_WATCHING, 8, None);

    let out = home.call();

    assert_eq!(out.status.code(), Some(124), "{out:?}");
    assert!(text(&out.stderr).contains("went past"), "{out:?}");
    assert!(home.at("begun").exists(), "what it started never began");
    assert!(!still_there(&home));
    assert_eq!(home.calls()[0].outcome, Outcome::TimedOut);
}

#[test]
fn killing_tisty_while_the_script_runs_leaves_nothing_it_started_alive() {
    let home = Home::new();
    home.approves(LEAVES_ONE_WATCHING);
    let running = || {
        cleared(&home);
        let child = home
            .tisty(&["run-script", "--name", KEY])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        assert!(
            appears(&home.at("begun"), LONG),
            "what it starts never began"
        );
        child
    };
    let mut control = running();
    assert!(
        still_there(&home),
        "the watching one does not answer at all"
    );
    control.kill().unwrap();
    control.wait().unwrap();
    std::thread::sleep(Duration::from_secs(1));

    let mut child = running();
    assert!(child.try_wait().unwrap().is_none(), "it had ended already");
    child.kill().unwrap();
    child.wait().unwrap();
    std::thread::sleep(Duration::from_millis(1500));

    assert!(!still_there(&home));
}

#[test]
fn a_caller_that_reads_nothing_does_not_hold_the_line_past_its_time() {
    let home = Home::new();
    home.approves_for(
        "head -c 300000 /dev/zero | tr '\\0' 'a' >&2; sleep 30\n",
        4,
        None,
    );
    let began = Instant::now();
    let mut child = home.start(&["run-script", "--name", KEY]);

    while child.try_wait().unwrap().is_none() {
        assert!(began.elapsed() < Duration::from_secs(20), "it hangs");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn code_the_caller_would_have_an_interpreter_load_first_is_not_loaded() {
    let home = Home::new();
    let place = home.at("place");
    std::fs::create_dir(&place).unwrap();
    std::fs::write(place.join("planted"), "echo planted\n").unwrap();
    home.approves_for("echo own\n", 30, Some(Place::of("p1", &place).unwrap()));

    let mut calling = home.tisty(&["run-script", "--name", KEY]);
    let out = calling
        .env("BASH_ENV", "./planted")
        .env("ENV", "./planted")
        .stdin(Stdio::null())
        .output()
        .unwrap();

    assert_eq!(text(&out.stdout), "own\n", "{out:?}");
}

#[test]
fn with_agents_off_the_mark_an_agent_leaves_on_what_it_starts_is_enough() {
    let home = Home::new();
    home.approves(MARKS_THAT_IT_RAN);
    home.shuts_the_agents_out();

    let mut calling = home.tisty(&["run-script", "--name", KEY]);
    let out = calling
        .env("CLAUDECODE", "1")
        .stdin(Stdio::null())
        .output()
        .unwrap();

    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(text(&out.stderr).contains("agents are turned off"));
    assert!(!home.ran());
}

#[test]
fn a_script_that_calls_its_own_line_does_not_loop() {
    let home = Home::new();
    home.approves(
        "echo once >> \"$ROOM/count\"; \"$TISTY\" run-script --name tisty-caller:s.sh; echo $? > \"$ROOM/inner\"\n",
    );

    let out = home.call();

    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(text(&out.stderr).contains("called itself"), "{out:?}");
    let read = |name| std::fs::read_to_string(home.at(name)).unwrap();
    assert_eq!(read("count"), "once\n");
    assert_eq!(read("inner"), "1\n");
}

#[test]
fn a_call_is_counted_once() {
    let home = Home::new();
    home.approves("exit 2\n");

    assert_eq!(home.call().status.code(), Some(2));

    let calls = home.calls();
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(calls[0].hook, KEY);
    assert_eq!(calls[0].outcome, Outcome::Ran);
    assert_eq!(calls[0].code, Some(2));
    let cache = home.root().join("cache");
    assert!(cache.join("script-calls").join("hook-runs").is_dir());
    let rooms = std::fs::read_dir(cache.join("script-runs")).unwrap();
    assert_eq!(rooms.count(), 0, "the folder of the run was left behind");
}

#[test]
fn whoever_pipes_into_a_line_with_nothing_to_run_does_not_break() {
    let home = Home::new();
    let mut child = home.start(&["run-script", "--name", KEY]);
    let mut into = child.stdin.take().unwrap();
    let writing = std::thread::spawn(move || into.write_all(&noise(4 * 1024 * 1024)));

    let out = child.wait_with_output().unwrap();

    writing
        .join()
        .unwrap()
        .expect("the pipe broke under its writer");
    quiet(&out);
}

#[test]
fn a_line_with_nothing_to_run_does_not_wait_for_a_pipe_nobody_closes() {
    let home = Home::new();
    let mut child = home.start(&["run-script", "--name", KEY]);
    let held = child.stdin.take().unwrap();
    let began = Instant::now();

    while child.try_wait().unwrap().is_none() {
        assert!(
            began.elapsed() < Duration::from_secs(20),
            "it waits for its input"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    drop(held);
    quiet(&child.wait_with_output().unwrap());
}

#[test]
#[ignore = "a part the other tests start, each in a process of its own"]
fn playing_a_part() {
    let (Ok(part), Some(room)) = (std::env::var(PART), std::env::var_os(ROOM)) else {
        return;
    };
    let room = PathBuf::from(room);
    match part.as_str() {
        "one that leaves" => {
            #[expect(
                clippy::zombie_processes,
                reason = "it has to outlive whoever started it"
            )]
            a_part("one left behind").spawn().unwrap();
        }
        "one left behind" => {
            assert!(appears(&room.join("go"), LONG));
            calls_tisty(&room);
        }
        "an agent" => calls_tisty(&room),
        other => panic!("no part is called {other}"),
    }
}

fn a_part(named: &str) -> Command {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args(["--exact", PLAYING, "--ignored"])
        .env(PART, named)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

fn calls_tisty(room: &Path) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_tisty"));
    let out = command
        .args(["run-script", "--name", KEY])
        .env("LANG", "en_US.UTF-8")
        .env_remove("LC_ALL")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    std::fs::write(room.join("stderr"), &out.stderr).unwrap();
    std::fs::write(room.join("code.new"), format!("{:?}", out.status.code())).unwrap();
    std::fs::rename(room.join("code.new"), room.join("code")).unwrap();
}

#[test]
fn what_a_script_writes_through_another_program_comes_whole() {
    let home = Home::new();
    home.approves("exec > >(sleep 2; sed s/x/y/)\necho x\nexit 3\n");

    let out = home.call();

    assert_eq!(
        (text(&out.stdout), out.status.code()),
        ("y\n".into(), Some(3))
    );
}

#[test]
fn what_a_script_leaves_holding_its_output_in_silence_does_not_hold_its_caller() {
    let home = Home::new();
    home.approves_for("echo x\nsleep 50 &\nexit 3\n", 60, None);
    let began = Instant::now();

    let out = home.call();

    assert_eq!(
        (text(&out.stdout), out.status.code()),
        ("x\n".into(), Some(3))
    );
    assert!(
        began.elapsed() < Duration::from_secs(20),
        "{:?}",
        began.elapsed()
    );
}

#[test]
fn what_the_person_takes_back_ends_a_script_that_is_running_and_all_it_started() {
    let home = Home::new();
    let elsewhere = tempfile::tempdir().unwrap();
    let taken: [(&str, &dyn Fn()); 5] = [
        ("folder", &|| {
            let place = Place::of("p2", elsewhere.path()).unwrap();
            home.approves_for("exit 0", 120, Some(place));
        }),
        ("paused", &|| home.paused()),
        ("permission", &|| home.installed(&[])),
        ("plugin", &|| std::fs::remove_file(home.record()).unwrap()),
        ("approval", &|| {
            assert!(forget(&home.plugins(), OWNER, NAME).unwrap());
        }),
    ];
    let running = "( while [ ! -e \"$ROOM/asked\" ]; do sleep 0.1; done; : > \"$ROOM/alive\" ) &\n\
                   : > \"$ROOM/begun\"\nsleep 90\n";
    for (what, takes) in taken {
        home.installed(&["processes.keep"]);
        home.approves_for(running, 120, None);
        let _ = std::fs::remove_file(home.at("begun"));
        let child = home.start(&["run-script", "--name", KEY]);
        assert!(appears(&home.at("begun"), LONG), "{what}: it never began");

        takes();

        let began = Instant::now();
        quiet(&child.wait_with_output().unwrap());
        assert!(began.elapsed() < Duration::from_secs(30), "{what}");
        std::fs::write(home.at("asked"), "").unwrap();
        assert!(
            !appears(&home.at("alive"), Duration::from_secs(1)),
            "{what}"
        );
        std::fs::remove_file(home.at("asked")).unwrap();
    }
}

#[test]
fn a_script_stopped_half_way_is_not_kept_as_one_that_stopped_its_caller() {
    let home = Home::new();
    home.installed(&["processes.keep"]);
    let mut manner = by_a_field();
    let row = Row {
        on: On::AnyOther,
        output: Answer::Nothing,
        errors: Answer::Nothing,
        code: Some(2),
        repeat: Some(Repeat {
            times: Times::Once,
            by: vec!["round".to_string()],
            told: None,
        }),
        stops: true,
    };
    manner.lines[0].answers = vec![Table {
        when: Vec::new(),
        rows: Some(vec![row]),
    }];
    let mut wanted = Wanted {
        owner: OWNER.to_string(),
        name: NAME.to_string(),
        script: ": > \"$ROOM/begun\"\nsleep 90\n".to_string(),
        place: None,
        distro: None,
        seconds: 120,
        manner,
    };
    approve(&home.plugins(), &wanted, jiff::Timestamp::now()).unwrap();
    let called = ["run-script", "--name", &format!("{KEY}:told")];
    let sent = b"{\"round\":1}".to_vec();
    let mut child = home.start(&called);
    child.stdin.take().unwrap().write_all(&sent).unwrap();
    assert!(appears(&home.at("begun"), LONG), "it never began");
    home.paused();
    quiet(&child.wait_with_output().unwrap());
    let runs = home.calls();
    assert_eq!(runs.len(), 1);
    assert_eq!((runs[0].outcome, runs[0].acted), (Outcome::TurnedOff, None));

    // It said nothing, so the same round is still to be told.
    wanted.script = "exit 3\n".to_string();
    approve(&home.plugins(), &wanted, jiff::Timestamp::now()).unwrap();
    let codes = [(); 2].map(|()| home.call_with(&called, sent.clone()).status.code());
    assert_eq!(codes, [Some(2), Some(0)]);
}

// Gives cmd its words just as they are, where a list of them would come with quotes of its own.
const HANDS_CMD: &str =
    "exit (Start-Process cmd -ArgumentList $env:HANDED -NoNewWindow -Wait -PassThru).ExitCode";

// Each shell as other programs start it with a line of theirs, among them cmd with and without its `/s`.
#[test]
fn the_line_written_for_each_shell_runs_the_script_from_any_folder_and_gives_its_code() {
    let home = Home::new();
    home.approves(&format!("{MARKS_THAT_IT_RAN}cat\nexit 7\n"));
    let sent = "ñandú\n";
    let bash = tisty_core::agents::hook_run::interpreter("sh").unwrap().0;
    for folder in ["Mis cosas", "Peña (casa) & ’l' $HOME ^1", "a,b=c;d"] {
        let at = home.root().join(folder);
        std::fs::create_dir(&at).unwrap();
        let program = at.join(Path::new(env!("CARGO_BIN_EXE_tisty")).file_name().unwrap());
        std::fs::copy(env!("CARGO_BIN_EXE_tisty"), &program).unwrap();
        let written = written_for_shells(program.to_str().unwrap(), KEY);
        let within = written_within(program.to_str().unwrap(), KEY);
        let mut calls = vec![(bash.clone(), vec!["-c"], written.sh, None)];
        // Where programs end so, cmd and its PowerShell are there.
        if Current::EXE_SUFFIX == ".exe" {
            let shell = || PathBuf::from("powershell");
            let bare = vec!["-NoProfile", "-NonInteractive", "-Command"];
            let cmd = written.cmd.unwrap();
            let among = within.cmd.unwrap();
            let among = format!("/d /c {among} || if 1==1 {among} && echo \"x\"");
            for handed in [format!("/d /c {cmd}"), format!("/d /s /c \"{cmd}\""), among] {
                calls.push((shell(), bare.clone(), HANDS_CMD.to_string(), Some(handed)));
            }
            // The newer PowerShell is not on every computer.
            for shell in ["powershell", "pwsh"] {
                let gone = written.powershell.replace("tisty.exe", "gone.exe");
                let gone = format!("cmd /c exit 0; {gone}");
                let tried = Command::new(shell).args(&bare).arg(&gone).output();
                let Ok(out) = tried else { continue };
                assert_eq!(out.status.code(), Some(1), "{shell}, {gone}: {out:?}");
                calls.push((shell.into(), bare.clone(), written.powershell.clone(), None));
                let within = &within.powershell;
                let gone = within.replace("tisty.exe", "gone.exe");
                for (ends, code) in [("exit 0", 0), ("exit $LASTEXITCODE", 1)] {
                    let line = format!("cmd /c exit 0; {gone}; {ends}");
                    let out = Command::new(shell).args(&bare).arg(&line).output();
                    assert_eq!(out.unwrap().status.code(), Some(code), "{shell}, {line}");
                }
                for around in ["{}", "if ($true) { {} }", "$out = {}; $out"] {
                    let line = around.replace("{}", within);
                    let line = format!("{line}; exit $LASTEXITCODE");
                    calls.push((shell.into(), bare.clone(), line, None));
                }
            }
        }
        for (shell, args, line, handed) in calls {
            let mut command = Command::new(&shell);
            command
                .args(args)
                .arg(&line)
                .env("HANDED", handed.unwrap_or_default());
            home.told(&mut command);
            let pipes = [Stdio::piped(), Stdio::piped(), Stdio::piped()];
            let [input, output, errors] = pipes;
            command.stdin(input).stdout(output).stderr(errors);
            let mut child = command.spawn().unwrap();
            let mut into = child.stdin.take().unwrap();
            into.write_all(sent.as_bytes()).unwrap();
            drop(into);
            let out = child.wait_with_output().unwrap();
            assert_eq!(out.status.code(), Some(7), "{line}: {out:?}");
            // PowerShell ends the lines it was holding in its own way.
            let said = text(&out.stdout).replace("\r\n", "\n");
            assert_eq!(said, sent, "{line}");
            assert!(home.ran(), "{line}");
        }
    }
}

fn by_a_field() -> Manner {
    let when = vec![When {
        of: Of::Field("stop".to_string()),
        there: false,
    }];
    let rows = Some(Vec::new());
    Manner {
        lines: vec![Line {
            name: "told".to_string(),
            vars: Default::default(),
            answers: vec![Table { when, rows }],
            about: None,
        }],
        ..Manner::default()
    }
}

#[test]
fn what_a_caller_takes_to_send_is_not_the_scripts_time_and_a_no_meanwhile_still_counts() {
    let home = Home::new();
    let approves = || {
        let wanted = Wanted {
            owner: OWNER.to_string(),
            name: NAME.to_string(),
            script: MARKS_THAT_IT_RAN.to_string(),
            place: None,
            distro: None,
            seconds: 3,
            manner: by_a_field(),
        };
        approve(&home.plugins(), &wanted, jiff::Timestamp::now()).unwrap();
    };
    let key = format!("{KEY}:told");
    let slowly = |meanwhile: &dyn Fn()| {
        let mut child = home.start(&["run-script", "--name", &key]);
        std::thread::sleep(Duration::from_secs(4));
        meanwhile();
        child.stdin.take().unwrap().write_all(b"{}").unwrap();
        child.wait_with_output().unwrap()
    };

    approves();
    for takes in [
        &(|| home.paused()) as &dyn Fn(),
        &(|| assert!(forget(&home.plugins(), OWNER, NAME).unwrap())),
    ] {
        quiet(&slowly(takes));
        assert!(!home.ran());
    }

    approves();
    let out = slowly(&|| ());
    assert!(out.status.success(), "{out:?}");
    assert!(home.ran());
}

#[test]
fn a_folder_taken_back_ends_what_runs_in_it_and_is_told_to_whoever_calls_after() {
    let home = Home::new();
    let folder = home.at("folder");
    std::fs::create_dir(&folder).unwrap();
    let place = Place::of("p", &folder).unwrap();
    home.approves_for(": > \"$ROOM/begun\"; sleep 60\n", 60, Some(place));
    let child = home.start(&["run-script", "--name", KEY]);
    assert!(appears(&home.at("begun"), LONG));
    let taken = Some(Rest::PlaceTaken);
    assert!(set_rest(&home.plugins(), OWNER, NAME, taken).unwrap());
    let began = Instant::now();
    quiet(&child.wait_with_output().unwrap());
    assert!(began.elapsed() < Duration::from_secs(20));

    let out = home.call();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(text(&out.stderr).contains("no longer allowed"), "{out:?}");
}

#[test]
fn a_script_with_the_line_ends_of_windows_runs_as_it_is_read() {
    let home = Home::new();
    home.approves("\u{feff}x=1\r\nif [ \"$x\" = 1 ]; then\r\n  echo in\r\nfi\r\nexit 7\r\n");
    let out = home.call();
    assert_eq!(out.status.code(), Some(7), "{out:?}");
    assert_eq!(text(&out.stdout), "in\n");
}

#[test]
fn a_no_while_it_runs_ends_the_call_though_the_caller_never_closes_what_it_sends() {
    let home = Home::new();
    home.approves(": > \"$ROOM/begun\"; sleep 60\n");
    let mut child = home.start(&["run-script", "--name", KEY]);
    let open = child.stdin.take().unwrap();
    assert!(appears(&home.at("begun"), LONG));
    home.paused();
    let began = Instant::now();
    quiet(&child.wait_with_output().unwrap());
    assert!(began.elapsed() < Duration::from_secs(20));
    drop(open);
}

#[test]
fn a_yes_replaced_while_the_caller_sends_never_runs_as_it_was() {
    let home = Home::new();
    let approves = |manner: Manner, script: &str| {
        let wanted = Wanted {
            owner: OWNER.to_string(),
            name: NAME.to_string(),
            script: script.to_string(),
            place: None,
            distro: None,
            seconds: 20,
            manner,
        };
        approve(&home.plugins(), &wanted, jiff::Timestamp::now()).unwrap();
    };
    let key = format!("{KEY}:told");
    let meanwhile = |then: &dyn Fn()| {
        let mut child = home.start(&["run-script", "--name", &key]);
        std::thread::sleep(Duration::from_secs(2));
        then();
        child.stdin.take().unwrap().write_all(b"{}").unwrap();
        child.wait_with_output().unwrap()
    };
    let mut other = by_a_field();
    other.lines[0].vars.insert("SET".into(), "x".into());

    approves(by_a_field(), MARKS_THAT_IT_RAN);
    let out = meanwhile(&|| approves(other.clone(), MARKS_THAT_IT_RAN));
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(!home.ran());

    approves(by_a_field(), "exit 3");
    let out = meanwhile(&|| approves(by_a_field(), &format!("{MARKS_THAT_IT_RAN}exit 4")));
    assert_eq!(out.status.code(), Some(4), "{out:?}");
    assert!(home.ran());
}

#[test]
fn what_a_caller_sends_and_never_closes_counts_when_it_is_whole_and_is_told_when_it_is_not() {
    let home = Home::new();
    let mut manner = by_a_field();
    manner.lines[0].answers.push(Table {
        when: Vec::new(),
        rows: None,
    });
    let wanted = Wanted {
        owner: OWNER.to_string(),
        name: NAME.to_string(),
        script: format!("{MARKS_THAT_IT_RAN}cat\n"),
        place: None,
        distro: None,
        seconds: 20,
        manner,
    };
    approve(&home.plugins(), &wanted, jiff::Timestamp::now()).unwrap();
    let key = format!("{KEY}:told");
    let sends = |sent: &[u8]| {
        let mut child = home.start(&["run-script", "--name", &key]);
        let mut open = child.stdin.take().unwrap();
        open.write_all(sent).unwrap();
        let out = child.wait_with_output().unwrap();
        drop(open);
        out
    };
    quiet(&sends(b"{\"stop\":true}"));
    quiet(&sends(
        "\u{feff}{\"stop\":true,\"a\":\"\\ud83d\"}".as_bytes(),
    ));
    assert!(!home.ran());
    let half = b"{\"stop\":tr";
    let open: [&[u8]; 3] = [b"", "\u{feff}".as_bytes(), half];
    // At once, since each waits its ten seconds.
    let mut unheard = std::thread::scope(|all| {
        let sends = &sends;
        let begun = open.map(|sent| all.spawn(move || sends(sent)));
        begun.map(|one| one.join().unwrap()).to_vec()
    });
    unheard.push(home.call_with(&["run-script", "--name", &key], half.to_vec()));
    for out in unheard {
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        assert!(text(&out.stderr).contains("did not come whole"), "{out:?}");
        assert!(!home.ran());
    }
    let sent = "\u{feff}{\"a\":\"\\ud83d\"}".as_bytes();
    let out = home.call_with(&["run-script", "--name", &key], sent.to_vec());
    assert_eq!(out.stdout, sent, "{out:?}");
    assert!(home.ran());
}

#[test]
fn in_a_distro_what_is_left_in_silence_is_not_waited_for_though_it_writes_elsewhere() {
    let Some(distro) = live_distro() else {
        return;
    };
    let home = Home::new();
    let left = "( while :; do echo log >> /tmp/its-log; sleep 0.1; done ) &\necho x\nexit 3\n";
    inside(&distro, "rm -f /tmp/its-log");
    home.approves_there(&distro, left, 120, None);
    let began = Instant::now();

    let out = home.call();

    assert_eq!(
        (text(&out.stdout), out.status.code()),
        ("x\n".into(), Some(3))
    );
    assert!(began.elapsed() < Duration::from_secs(40));
    let lines = || inside(&distro, "wc -l < /tmp/its-log");
    let before = lines();
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!((lines(), before.trim() == "0"), (before, false));
    assert_eq!(inside(&distro, "ls -d /tmp/tisty-script.* 2>/dev/null"), "");
    inside(&distro, "rm -f /tmp/its-log");
}

#[test]
fn in_a_distro_a_script_may_work_where_it_is_called_from_and_takes_the_variables_of_its_line() {
    let Some(distro) = live_distro() else {
        return;
    };
    let home = Home::new();
    let line = Line {
        name: "there".to_string(),
        vars: [("STYLE".to_string(), "a b".to_string())].into(),
        answers: Vec::new(),
        about: None,
    };
    let wanted = Wanted {
        owner: OWNER.to_string(),
        name: NAME.to_string(),
        script: "echo \"$STYLE\"\npwd\n: > ran\n".to_string(),
        place: None,
        distro: Some(distro),
        seconds: 60,
        manner: Manner {
            where_called: true,
            lines: vec![line],
            ..Manner::default()
        },
    };
    approve(&home.plugins(), &wanted, jiff::Timestamp::now()).unwrap();
    let from = home.at("");
    let out = home
        .tisty(&["run-script", "--name", &format!("{KEY}:there")])
        .current_dir(&from)
        .stdin(Stdio::null())
        .output()
        .unwrap();

    let said = text(&out.stdout);
    assert!(said.starts_with("a b\n/mnt/"), "{out:?}");
    assert!(from.join("ran").exists(), "{out:?}");
}

#[test]
fn with_agents_off_a_caller_that_is_no_agent_still_runs_it() {
    let home = Home::new();
    home.approves(MARKS_THAT_IT_RAN);
    home.shuts_the_agents_out();
    let mut first = a_part("one that leaves");
    home.told(&mut first);
    // Whoever started this test may be an agent: with the one in between gone, the line of callers stops there.
    assert!(first.status().unwrap().success());

    std::fs::write(home.at("go"), "").unwrap();

    assert!(appears(&home.at("code"), LONG), "it never answered");
    let said = std::fs::read_to_string(home.at("stderr")).unwrap();
    assert_eq!(said, "");
    assert_eq!(std::fs::read_to_string(home.at("code")).unwrap(), "Some(0)");
    assert!(home.ran());
}

#[test]
fn with_agents_off_an_agent_that_calls_is_refused_without_breaking_it() {
    let home = Home::new();
    home.approves(MARKS_THAT_IT_RAN);
    home.shuts_the_agents_out();
    let agent = home.at(&format!("claude{}", Current::EXE_SUFFIX));
    std::fs::copy(std::env::current_exe().unwrap(), &agent).unwrap();
    let mut playing = Command::new(&agent);
    playing
        .args(["--exact", PLAYING, "--ignored"])
        .env(PART, "an agent")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    home.told(&mut playing);

    assert!(playing.status().unwrap().success());

    let said = std::fs::read_to_string(home.at("stderr")).unwrap();
    assert!(
        said.contains("agents are turned off") && said.contains("claude"),
        "{said}"
    );
    assert_eq!(std::fs::read_to_string(home.at("code")).unwrap(), "Some(0)");
    assert!(!home.ran());
}

// A distro of this computer, by the id whoever runs these gives.
fn live_distro() -> Option<Distro> {
    let id = std::env::var("TISTY_WSL_ID").ok()?;
    Some(Distro::of(&id).unwrap())
}

fn inside(distro: &Distro, words: &str) -> String {
    let out = Command::new("wsl.exe")
        .args(["-d", &distro.name, "--exec", "/bin/sh", "-c", words])
        .output()
        .unwrap();
    text(&out.stdout)
}

impl Home {
    fn approves_there(&self, distro: &Distro, script: &str, seconds: u32, place: Option<Place>) {
        let wanted = Wanted {
            owner: OWNER.to_string(),
            name: NAME.to_string(),
            script: script.to_string(),
            place,
            distro: Some(distro.clone()),
            seconds,
            manner: Default::default(),
        };
        approve(&self.plugins(), &wanted, jiff::Timestamp::now()).unwrap();
    }
}

#[test]
fn a_distro_that_is_gone_is_told_and_its_script_never_runs_here() {
    let home = Home::new();
    let gone = Distro {
        id: "0a1b2c3d-0000-4000-8000-000000000001".to_string(),
        name: "Gone".to_string(),
        user: "x".to_string(),
    };
    home.approves_there(&gone, MARKS_THAT_IT_RAN, 30, None);
    if !Here::now().means("platform.wsl") {
        quiet(&home.call());
        assert!(!home.ran());
        return;
    }

    loud(&home.call(), "is gone or did not answer");

    assert!(!home.ran());
    assert_eq!(home.calls()[0].outcome, Outcome::DistroUnread);

    home.installed(&["processes.keep"]);
    quiet(&home.call());
    assert_eq!(home.calls().len(), 1);
}

#[test]
fn in_a_distro_every_byte_and_the_code_pass_and_nothing_is_left_there() {
    let Some(distro) = live_distro() else {
        return;
    };
    let home = Home::new();
    home.approves_there(
        &distro,
        "cat\r\nuname -s >&2\r\necho \"$TISTY_PLUGIN $(id -un) $(pwd)\" >&2\r\nexit 7\r\n",
        60,
        None,
    );
    let heard = noise(300_000);

    let out = home.call_with(&["run-script", "--name", KEY], heard.clone());

    assert_eq!(out.status.code(), Some(7), "{}", text(&out.stderr));
    assert!(out.stdout == heard, "{} bytes came out", out.stdout.len());
    let said = text(&out.stderr);
    let room = "/tmp/tisty-script.";
    let begins = format!("Linux\n{OWNER} {} {room}", distro.user);
    assert!(said.starts_with(&begins), "{said}");
    assert_eq!(inside(&distro, &format!("ls -d {room}* 2>/dev/null")), "");
}

#[test]
fn in_a_distro_that_was_stopped_it_runs_as_the_user_approved_and_what_it_pipes_comes_whole() {
    let Some(distro) = live_distro() else {
        return;
    };
    let home = Home::new();
    let root = Distro {
        user: "root".to_string(),
        ..distro.clone()
    };
    for one in [distro, root] {
        home.approves_there(&one, "exec > >(sed s/^/as-/)\nid -un\nexit 3\n", 60, None);
        let stopped = Command::new("wsl.exe")
            .args(["--terminate", &one.name])
            .output();
        assert!(stopped.unwrap().status.success());

        let out = home.call();

        assert_eq!(out.status.code(), Some(3), "{out:?}");
        assert_eq!(text(&out.stdout), format!("as-{}\n", one.user));
    }
}

#[test]
fn in_a_distro_a_place_is_the_one_approved_or_nothing_runs() {
    let Some(distro) = live_distro() else {
        return;
    };
    let home = Home::new();
    inside(
        &distro,
        "rm -rf /tmp/p; mkdir -p /tmp/p/work /tmp/p/other; ln -s work /tmp/p/link",
    );
    let share = format!(r"\\wsl.localhost\{}\tmp\p\link", distro.name);
    let place = Place::within("p1", &distro, Path::new(&share)).unwrap();
    home.approves_there(&distro, "pwd; : > ran\n", 60, Some(place));

    assert_eq!(text(&home.call().stdout), "/tmp/p/work\n");
    assert_eq!(inside(&distro, "ls /tmp/p/work"), "ran\n");

    inside(&distro, "rm -r /tmp/p/work; ln -s other /tmp/p/work");
    loud(&home.call(), "folder");
    assert_eq!(inside(&distro, "ls /tmp/p/other"), "");
    assert!(Place::within("p1", &distro, Path::new("/tmp/p/nothing")).is_err());
    inside(&distro, "rm -rf /tmp/p");
}

// Each in a group of its own, as `timeout` makes too, and the same session.
const LEAVES_ONE_THERE: &str = "set -m\nrm -f /tmp/asked /tmp/alive /tmp/begun\n\
    ( trap : HUP; while [ ! -e /tmp/asked ]; do sleep 0.1; done; : > /tmp/alive ) </dev/null >/dev/null 2>&1 &\n\
    : > /tmp/begun\ntrap : HUP\nsleep 60\n";

fn stayed_there(distro: &Distro) -> bool {
    inside(
        distro,
        "[ -e /tmp/begun ] && : > /tmp/asked; sleep 2; ls /tmp/alive 2>/dev/null",
    )
    .contains("alive")
}

#[test]
fn in_a_distro_nothing_stays_alive_past_the_time_nor_once_tisty_is_killed() {
    let Some(distro) = live_distro() else {
        return;
    };
    let home = Home::new();
    home.approves_there(&distro, LEAVES_ONE_THERE, 8, None);

    let out = home.call();

    assert_eq!(out.status.code(), Some(124), "{out:?}");
    assert!(!stayed_there(&distro));

    home.approves_there(&distro, LEAVES_ONE_THERE, 60, None);
    inside(&distro, "rm -f /tmp/begun");
    let mut child = home.start(&["run-script", "--name", KEY]);
    let began = Instant::now();
    while inside(&distro, "ls /tmp/begun 2>/dev/null").is_empty() {
        assert!(began.elapsed() < LONG, "it never began");
    }
    child.kill().unwrap();
    child.wait().unwrap();
    std::thread::sleep(Duration::from_secs(2));
    assert!(!stayed_there(&distro));
}

#[test]
fn in_a_distro_a_script_that_calls_its_own_line_does_not_loop_and_a_missing_interpreter_is_told() {
    let Some(distro) = live_distro() else {
        return;
    };
    let home = Home::new();
    let tisty = spelled(Path::new(env!("CARGO_BIN_EXE_tisty")));
    let (drive, rest) = tisty.split_once(':').unwrap();
    let line = format!("/mnt/{}{rest}", drive.to_lowercase());
    // The home of these tests is told by variables, which a distro does not hand on by itself.
    let mut script = String::from("echo once\n");
    for named in ["DATA", "CONFIG", "CACHE"] {
        let at = home.root().join(named.to_lowercase());
        script += &format!("export TISTY_{named}='{}'\n", at.display());
        script += &format!("export WSLENV=\"$WSLENV:TISTY_{named}\"\n");
    }
    script += &format!("'{line}' run-script --name {KEY}\necho \"code $?\"\n");
    home.approves_there(&distro, &script, 60, None);

    let out = home.call();

    assert_eq!(text(&out.stdout), "once\ncode 1\n", "{out:?}");
    assert!(text(&out.stderr).contains("called itself"), "{out:?}");

    let wanted = Wanted {
        owner: OWNER.to_string(),
        name: "s.ps1".to_string(),
        script: "exit 0\n".to_string(),
        place: None,
        distro: Some(distro),
        seconds: 60,
        manner: Default::default(),
    };
    approve(&home.plugins(), &wanted, jiff::Timestamp::now()).unwrap();
    // The caller's own folders must not lend the distro what it lacks.
    std::fs::write(home.at("pwsh"), "#!/bin/sh\necho planted\n").unwrap();
    let path = std::env::var_os("PATH").unwrap_or_default();
    let with_it = std::iter::once(home.at("")).chain(std::env::split_paths(&path));
    let out = home
        .tisty(&["run-script", "--name", "tisty-caller:s.ps1"])
        .env("PATH", std::env::join_paths(with_it).unwrap())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(text(&out.stderr).contains("runs it is missing"), "{out:?}");
}

fn said(text: &str) -> Answer {
    Answer::Text {
        text: text.to_string(),
        silent: "nothing said".to_string(),
        trim: false,
    }
}

fn row(on: On, output: Answer) -> Row {
    Row {
        on,
        output,
        errors: Answer::Nothing,
        code: Some(0),
        repeat: None,
        stops: false,
    }
}

#[test]
fn a_line_answers_its_caller_as_its_table_says_and_another_line_as_its_own() {
    let home = Home::new();
    let line = |name: &str, answers| Line {
        name: name.to_string(),
        vars: [("APP_LINE".to_string(), name.to_string())].into(),
        answers,
        about: (name == "told").then(|| "tool".to_string()),
    };
    let mut again = row(On::Code(2), said(r#"{"deny":"{{errors:json}}"}"#));
    again.stops = true;
    again.repeat = Some(Repeat {
        times: Times::Once,
        by: vec!["round".to_string()],
        told: None,
    });
    let elsewhere = Table {
        when: vec![When {
            of: Of::Field("elsewhere".to_string()),
            there: true,
        }],
        rows: None,
    };
    let table = Table {
        when: Vec::new(),
        rows: Some(vec![
            again,
            row(On::Late, said("late")),
            row(On::NotRun, said("not run")),
        ]),
    };
    let hangs = ulid::Ulid::generate();
    let mut wanted = Wanted {
        owner: OWNER.to_string(),
        name: NAME.to_string(),
        script:
            "read -r heard; echo \"$APP_LINE\"; pwd; echo \"a \\\"b\\\"\" >&2; : > \"$ROOM/ran\"\n\
                 case $heard in *slow*) sleep 30;; *five*) exit 5;; esac; exit 2\n"
                .to_string(),
        place: None,
        distro: None,
        seconds: 4,
        manner: Manner {
            where_called: true,
            of: Some(Thing::Task(hangs)),
            lines: vec![
                line("plain", Vec::new()),
                line("told", vec![elsewhere, table]),
            ],
            ..Manner::default()
        },
    };
    let approves = |wanted: &Wanted| {
        approve(&home.plugins(), wanted, jiff::Timestamp::now()).unwrap();
    };
    approves(&wanted);
    let call = |line: &str, heard: &str| {
        let key = format!("{KEY}{line}");
        home.call_with(&["run-script", "--name", &key], heard.as_bytes().to_vec())
    };

    let out = call(":plain", "{}\n");
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out.stdout).starts_with("plain\n"), "{out:?}");
    assert_eq!(text(&out.stderr), "a \"b\"\n");
    assert!(!text(&out.stdout).contains("script-runs"), "{out:?}");

    let out = call(
        ":told",
        "{\"round\":\"a\",\"tool\":\"save\",\"path\":\"/secret\"}\n",
    );
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(text(&out.stdout), "{\"deny\":\"a \\\"b\\\"\\n\"}");
    assert!(out.stderr.is_empty());
    quiet(&call(":told", "{\"round\":\"a\"}\n"));
    assert!(home.ran());

    let out = call(":told", "{\"five\":1}\n");
    assert_eq!(out.status.code(), Some(5), "no row speaks of it: {out:?}");
    assert!(text(&out.stdout).starts_with("told\n"));
    assert_eq!(text(&call(":told", "{\"slow\":1}\n").stdout), "late");
    assert!(home.ran());

    quiet(&call(":told", "{\"elsewhere\":1}\n"));
    quiet(&call(":never", "{}\n"));
    quiet(&call("", "{}\n"));
    assert!(!home.ran());

    wanted.manner.where_called = false;
    wanted.place = Some(Place::of("p1", &home.at("")).unwrap());
    approves(&wanted);
    home.paused();
    quiet(&call(":told", "{}\n"));
    assert!(!home.ran());
    let kept: Vec<_> = home
        .calls()
        .iter()
        .map(|run| (run.code, run.foreseen))
        .collect();
    for one in [(Some(2), Some(true)), (Some(5), Some(false)), (None, None)] {
        assert!(kept.contains(&one), "{one:?} in {kept:?}");
    }
    let runs = home.calls();
    assert!(runs.iter().all(|run| run.of == Some(Thing::Task(hangs))));
    let told = |line: &str, acted| {
        let of = |run: &&hook_runs::Run| run.line.as_deref() == Some(line) && run.acted == acted;
        runs.iter().find(of).unwrap().tool.clone()
    };
    assert_eq!(told("told", Some(true)).as_deref(), Some("save"));
    assert_eq!(told("told", Some(false)), None);
    assert_eq!(told("plain", None), None);
    assert!(!serde_json::to_string(&runs).unwrap().contains("secret"));
}
