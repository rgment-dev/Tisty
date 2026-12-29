use std::process::Stdio;
use std::sync::atomic::{AtomicU32, Ordering};

use super::*;

static NEXT: AtomicU32 = AtomicU32::new(0);

/// A length to sleep for that no other test, nor anybody else, sleeps for: it is what tells them apart.
fn length() -> String {
    let next = NEXT.fetch_add(1, Ordering::SeqCst);
    format!("{}{}", std::process::id(), 100 + next)
}

fn sleeping(length: &str) -> usize {
    let all = Command::new("/bin/ps").args(["-axo", "command="]).output();
    let all = String::from_utf8_lossy(&all.unwrap().stdout).into_owned();
    let asleep = [format!("sleep {length}"), format!("/bin/sleep {length}")];
    all.lines()
        .filter(|line| asleep.iter().any(|one| one == line.trim()))
        .count()
}

fn led(script: &str) -> Held {
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", script])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    Current.led(command).unwrap()
}

fn until(asleep: usize, length: &str) {
    let began = Instant::now();
    while sleeping(length) != asleep {
        assert!(
            began.elapsed() < Duration::from_secs(20),
            "never {asleep} asleep, still {}",
            sleeping(length)
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn let_go(held: Held) {
    let Held { mut child, leash } = held;
    drop(leash);
    child.wait().unwrap();
}

#[test]
#[ignore = "the guard, which the other tests start in a process of its own"]
fn standing_guard() {
    guard();
}

#[test]
fn those_that_lost_their_parent_their_group_and_their_environment_end_too() {
    let length = length();
    let held = led(&format!(
        "nohup sleep {length} >/dev/null 2>&1 & \
         env -i /usr/bin/perl -MPOSIX -e 'fork&&exit;setsid();fork&&exit;exec qw(/bin/sleep {length})'; \
         (sleep {length} &); sleep {length}"
    ));
    until(4, &length);

    let_go(held);

    assert_eq!(sleeping(&length), 0);
}

#[test]
fn an_agent_that_leaves_at_once_takes_what_it_left() {
    let length = length();
    let Held { mut child, leash } = led(&format!("sleep {length} & exit 0"));

    child.wait().unwrap();

    assert_eq!(sleeping(&length), 0);
    drop(leash);
}

#[test]
fn with_its_guard_ended_first_the_agent_ends_as_it_is_let_go() {
    let length = length();
    let held = led(&format!("(sleep {length} &); sleep {length}"));
    until(2, &length);
    let guard = held.child.id().to_string();
    let killed = Command::new("/bin/kill").args(["-9", &guard]).status();
    assert!(killed.unwrap().success());

    let_go(held);

    until(0, &length);
}

#[test]
fn letting_go_of_one_leaves_the_others_as_they_were() {
    let lengths: Vec<String> = (0..4).map(|_| length()).collect();
    let all: Vec<Held> = std::thread::scope(|at_once| {
        let each = lengths
            .iter()
            .map(|one| at_once.spawn(move || led(&format!("sleep {one}"))));
        each.collect::<Vec<_>>()
            .into_iter()
            .map(|one| one.join().unwrap())
            .collect()
    });
    for one in &lengths {
        until(1, one);
    }

    for (at, held) in all.into_iter().enumerate() {
        let began = Instant::now();
        let_go(held);
        assert!(
            began.elapsed() < Duration::from_secs(3),
            "held up by another"
        );
        assert_eq!(sleeping(&lengths[at]), 0);
        assert!(lengths[at + 1..].iter().all(|one| sleeping(one) == 1));
    }
}

#[test]
fn the_agent_does_not_hear_of_its_guard() {
    let room = tempfile::tempdir().unwrap();
    let told = room.path().join("told");

    let at = told.display();
    let held = led(&format!("env > '{at}.part' && mv '{at}.part' '{at}'"));
    let began = Instant::now();
    while !told.exists() {
        assert!(began.elapsed() < Duration::from_secs(20), "never told");
        std::thread::sleep(Duration::from_millis(20));
    }
    let_go(held);

    assert!(
        !std::fs::read_to_string(told)
            .unwrap()
            .contains("TISTY_GUARD")
    );
}
