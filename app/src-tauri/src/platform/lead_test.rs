//! An agent that is this same test program, and what it starts, ended for real on the system the tests run on.

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tisty_platform::Processes;
use tisty_talks::open::{Open, Opening, Patience};
use tisty_talks::pieces::By;
use tisty_talks::talk::{Errand, State, Why};

use super::{Current, Lead};

const PLAYING: &str = "platform::lead_test::playing_a_part";
const PART: &str = "TISTY_LEAD_PART";
const ROOM: &str = "TISTY_LEAD_ROOM";
const LONG: Duration = Duration::from_secs(50);
const SILENCE: Duration = Duration::from_secs(3);

const ARGS: [&str; 4] = ["--exact", PLAYING, "--ignored", "--nocapture"];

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

fn part(named: &str, room: &Path) -> Command {
    let mut one = Command::new(std::env::current_exe().unwrap());
    one.args(ARGS)
        .env(PART, named)
        .env(ROOM, room)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    one
}

fn opened(agent: &'static str, room: &Path) -> Open {
    let opening = Opening {
        knows: &[],
        program: std::env::current_exe().unwrap(),
        args: ARGS.map(str::to_owned).to_vec(),
        room: room.to_path_buf(),
        errand: Errand::Talk {
            folder: room.to_path_buf(),
            resume: None,
            cut: false,
        },
        patience: Patience {
            stops: Duration::from_millis(200),
            leaves: Duration::from_millis(500),
            ..Patience::default()
        },
    };
    let begin = |mut command: Command| {
        command.env(PART, agent).env(ROOM, room);
        Current.led(command)
    };
    Open::begin(opening, &begin, Box::new(|| {})).unwrap()
}

fn until(open: &Open, state: State) {
    let began = Instant::now();
    while open.read(|talk| talk.state()) != state {
        let now = open.read(|talk| talk.state());
        assert!(began.elapsed() < LONG, "still {now:?}, never {state:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Opens it and has it leave something running that no longer hangs from it.
fn at_work(agent: &'static str, room: &Path) -> Open {
    let open = opened(agent, room);
    until(&open, State::Resting);
    open.with(|talk| talk.say(By::Person, "go", &[])).unwrap();
    assert!(
        appears(&room.join("begun"), LONG),
        "what it starts never began"
    );
    open
}

fn still_there(room: &Path) -> bool {
    std::fs::write(room.join("asked"), "").unwrap();
    appears(&room.join("alive"), SILENCE)
}

fn answer_lines(deaf: bool, room: &Path) {
    for line in std::io::stdin().lock().lines() {
        let Ok(said) = line.map(|line| serde_json::from_str::<Value>(&line).unwrap()) else {
            return;
        };
        let result = match said["method"].as_str().unwrap_or_default() {
            "initialize" => json!({ "protocolVersion": 1, "agentCapabilities": {} }),
            "session/new" => json!({ "sessionId": "s1" }),
            "session/prompt" => {
                part("one between", room).status().unwrap();
                continue;
            }
            _ => continue,
        };
        let mut out = std::io::stdout().lock();
        writeln!(
            out,
            "{}",
            json!({ "jsonrpc": "2.0", "id": said["id"], "result": result })
        )
        .unwrap();
        out.flush().unwrap();
    }
    if deaf {
        std::thread::sleep(LONG);
    }
}

#[test]
fn one_can_be_held_on_the_system_the_tests_run_on() {
    assert!(Current.leads());
}

#[test]
#[ignore = "a part the other tests start, each in a process of its own"]
fn playing_a_part() {
    let (Ok(named), Some(room)) = (std::env::var(PART), std::env::var_os(ROOM)) else {
        return;
    };
    let room = PathBuf::from(room);
    match named.as_str() {
        "an agent" => answer_lines(false, &room),
        "a deaf agent" => answer_lines(true, &room),
        "an agent that falls" => {
            let falls = room.clone();
            std::thread::spawn(move || {
                assert!(appears(&falls.join("begun"), LONG));
                std::process::abort();
            });
            answer_lines(true, &room);
        }
        #[expect(
            clippy::zombie_processes,
            reason = "it has to outlive whoever started it"
        )]
        "one between" => {
            let mut left = part("the one left", &room);
            // A group of its own, as an agent gives a command it runs and a server left in the background keeps.
            Current.alone(&mut left);
            left.spawn().unwrap();
        }
        "the one left" => {
            std::fs::write(room.join("begun"), "").unwrap();
            if appears(&room.join("asked"), LONG) {
                std::fs::write(room.join("alive"), "").unwrap();
            }
        }
        "Tisty" => {
            let _open = at_work("a deaf agent", &room);
            std::process::abort();
        }
        other => panic!("no part is called {other}"),
    }
}

#[test]
fn closing_leaves_nothing_of_an_agent_cut_midway() {
    let room = tempfile::tempdir().unwrap();
    let open = at_work("an agent", room.path());

    open.close();

    assert!(!open.is_running());
    assert_eq!(open.read(|talk| talk.state()), State::Closed(Why::Done));
    assert!(!still_there(room.path()));
}

#[test]
fn an_agent_that_does_not_leave_is_ended_past_its_time() {
    let room = tempfile::tempdir().unwrap();
    let open = at_work("a deaf agent", room.path());
    let asked = Instant::now();

    open.close();

    assert!(
        asked.elapsed() < Duration::from_secs(10),
        "{:?}",
        asked.elapsed()
    );
    assert!(!still_there(room.path()));
}

#[test]
fn an_agent_that_falls_takes_what_it_left_running() {
    let room = tempfile::tempdir().unwrap();
    let open = at_work("an agent that falls", room.path());

    open.wait();

    assert_eq!(open.read(|talk| talk.state()), State::Closed(Why::Gone));
    assert!(!still_there(room.path()));
}

#[test]
fn letting_go_of_it_with_no_goodbye_leaves_nothing_either() {
    let room = tempfile::tempdir().unwrap();
    let open = at_work("a deaf agent", room.path());

    drop(open);
    // Nobody is left to wait on, so what ends it is given the time it takes.
    std::thread::sleep(Duration::from_secs(2));

    assert!(!still_there(room.path()));
}

#[test]
fn tisty_falling_takes_the_agent_and_all_it_started() {
    let room = tempfile::tempdir().unwrap();

    let fell = part("Tisty", room.path()).status().unwrap();

    assert!(!fell.success());
    assert!(
        room.path().join("begun").exists(),
        "it never got to work, so its silence proves nothing"
    );
    std::thread::sleep(Duration::from_secs(2));
    assert!(!still_there(room.path()));
}

#[test]
fn a_program_that_is_not_there_leaves_nothing_waiting() {
    let room = tempfile::tempdir().unwrap();

    assert!(
        Current
            .led(Command::new(room.path().join("nobody")))
            .is_err()
    );
}
