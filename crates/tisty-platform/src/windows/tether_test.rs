use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use crate::{Current, Processes, Tether, Tied};

const PART: &str = "TISTY_TETHER_PART";
const ROOM: &str = "TISTY_TETHER_ROOM";
const PLAYING: &str = "system::tether::tests::playing_tisty";
const LONG: Duration = Duration::from_secs(40);
const SILENCE: Duration = Duration::from_secs(3);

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

// This same test program plays Tisty, what it starts and what that one starts in turn.
fn part(named: &str, room: &Path) -> Command {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args(["--exact", PLAYING, "--ignored"])
        .env(PART, named)
        .env(ROOM, room)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

fn held_tree(room: &Path) -> (Child, Tied) {
    let mut command = part("the child", room);
    Current.alone(&mut command);
    let child = command.spawn().unwrap();
    let tie = Current.tethered(&child).unwrap();
    assert!(
        appears(&room.join("begun"), LONG),
        "what it started never began, so its silence proves nothing"
    );
    (child, tie)
}

fn still_there(room: &Path, within: Duration) -> bool {
    std::fs::write(room.join("asked"), "").unwrap();
    appears(&room.join("alive"), within)
}

#[test]
#[ignore = "a part the other tests start, each in a process of its own"]
fn playing_tisty() {
    let (Ok(named), Some(room)) = (std::env::var(PART), std::env::var_os(ROOM)) else {
        return;
    };
    let room = PathBuf::from(room);
    match named.as_str() {
        "Tisty" => {
            let _tree = held_tree(&room);
            std::fs::write(room.join("holding"), "").unwrap();
            std::thread::sleep(LONG);
        }
        "the child" => {
            part("the one left", &room).status().unwrap();
        }
        "the one left" => {
            std::fs::write(room.join("begun"), "").unwrap();
            if appears(&room.join("asked"), LONG) {
                std::fs::write(room.join("alive"), "").unwrap();
            }
        }
        other => panic!("no part is called {other}"),
    }
}

#[test]
fn a_holder_that_is_killed_takes_the_whole_tree_with_it() {
    let room = tempfile::tempdir().unwrap();
    let mut holder = part("Tisty", room.path()).spawn().unwrap();
    assert!(appears(&room.path().join("holding"), LONG));

    holder.kill().unwrap();
    holder.wait().unwrap();
    std::thread::sleep(Duration::from_secs(1));

    assert!(!still_there(room.path(), SILENCE));
}

#[test]
fn dropping_the_tie_ends_the_child_and_all_it_started() {
    let room = tempfile::tempdir().unwrap();
    let (mut child, tie) = held_tree(room.path());

    drop(tie);
    child.wait().unwrap();
    std::thread::sleep(Duration::from_secs(1));

    assert!(!still_there(room.path(), SILENCE));
}

#[test]
fn a_loosed_tie_ends_none_of_it() {
    let room = tempfile::tempdir().unwrap();
    let (mut child, tie) = held_tree(room.path());

    tie.loosed();
    std::thread::sleep(Duration::from_secs(1));

    assert!(still_there(room.path(), LONG), "what was let go was ended");
    assert!(child.wait().unwrap().success());
}
