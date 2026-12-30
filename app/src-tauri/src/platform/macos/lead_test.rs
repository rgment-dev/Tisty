use std::process::Stdio;
use std::sync::atomic::AtomicU32;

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
    assert!(Current.held_for_another());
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

/// Tisty, fallen with another program of its own still holding the leash.
#[allow(unsafe_code)]
#[test]
#[ignore = "a part of the test below, in a process of its own"]
fn falling_with_the_leash_in_other_hands() {
    let Ok(length) = std::env::var("TISTY_LEAD_LENGTH") else {
        return;
    };
    let _held = led(&format!("sleep {length}"));
    until(1, &length);
    for one in 3..256 {
        // SAFETY: it only says who inherits a descriptor, if there is one by that number.
        unsafe { libc::fcntl(one, libc::F_SETFD, 0) };
    }
    let holder = Command::new("/bin/sleep").arg("15").spawn();
    assert!(holder.is_ok());
    std::process::abort();
}

#[test]
fn tisty_falling_is_seen_with_its_leash_still_held_by_another() {
    let length = length();
    let fell = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "platform::system::lead::tests::falling_with_the_leash_in_other_hands",
            "--ignored",
        ])
        .env("TISTY_LEAD_LENGTH", &length)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(!fell.success());

    std::thread::sleep(Duration::from_secs(4));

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
fn a_guard_told_to_end_ends_the_agent_first() {
    let length = length();
    let Held { mut child, leash } = led(&format!("(sleep {length} &); sleep {length}"));
    until(2, &length);

    let told = Command::new("/bin/kill")
        .args(["-TERM", &child.id().to_string()])
        .status();
    assert!(told.unwrap().success());
    child.wait().unwrap();

    assert_eq!(sleeping(&length), 0);
    drop(leash);
}

#[test]
fn a_chain_where_each_starts_the_next_and_ends_is_cut() {
    let room = tempfile::tempdir().unwrap();
    let beat = room.path().join("beat");
    // It ends by itself after a while, whatever this test finds.
    // The first one stays: with it gone the guard would end the rest before anybody lets go.
    let chain = "$t=time+20; if(fork){sleep 20; exit} while(time<$t){fork&&exit; open(F,'>',$ARGV[0]); print F $$; close F; select(undef,undef,undef,.0001)}";
    let mut command = Command::new("/usr/bin/perl");
    command.args(["-e", chain]).arg(&beat).stdin(Stdio::null());
    let held = Current.led(command).unwrap();
    let last = || std::fs::read_to_string(&beat).unwrap_or_default();
    let began = Instant::now();
    while last().is_empty() {
        assert!(began.elapsed() < Duration::from_secs(20), "it never began");
        std::thread::sleep(Duration::from_millis(20));
    }
    std::thread::sleep(Duration::from_millis(300));

    let_go(held);

    let left = last();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(last(), left);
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

#[test]
fn only_the_same_program_that_was_so_from_the_start_is_taken_for_tisty() {
    let mut other = Command::new("/bin/sleep").arg("20").spawn().unwrap();
    let of_another = is_this_one(other.id());
    other.kill().unwrap();
    other.wait().unwrap();
    assert!(!of_another);
    // The same program, and started after this one: as one that took its place would be.
    let mut later = Command::new(std::env::current_exe().unwrap());
    later.args([
        "--exact",
        "platform::system::lead::tests::a_while",
        "--ignored",
    ]);
    let mut later = later.stdout(Stdio::null()).spawn().unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let started_later = (program_of(later.id()), is_this_one(later.id()));
    later.kill().unwrap();
    later.wait().unwrap();
    let this = std::env::current_exe().unwrap().canonicalize().unwrap();
    assert_eq!(started_later, (Some(this), false));
    assert!(!is_this_one(1));
}

#[test]
#[ignore = "a program that only waits, started by the test above"]
fn a_while() {
    std::thread::sleep(Duration::from_secs(20));
}

#[test]
fn only_where_the_system_says_who_started_it_is_one_led() {
    for new in ["macOS 14.1", "macOS 15.0", "macOS 27.0.1"] {
        assert!(tells_who_starts(new), "{new}");
    }
    for old in ["macOS 14.0", "macOS 14", "macOS 13.6.9", "macOS"] {
        assert!(!tells_who_starts(old), "{old}");
    }
}
