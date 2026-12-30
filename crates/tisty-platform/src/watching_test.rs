use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use super::*;

const LONG: Duration = Duration::from_secs(20);
const STILL: Duration = Duration::from_millis(700);

const QUICK: Pace = Pace {
    calm: Duration::from_millis(100),
    longest: Duration::from_millis(400),
    round: Duration::from_millis(50),
    slowest: Duration::from_millis(50),
    same: Duration::from_millis(50),
};

/// Never looks again by itself, so what is heard came from the system.
const TOLD_ONLY: Pace = Pace {
    round: Duration::from_secs(3600),
    slowest: Duration::from_secs(3600),
    ..QUICK
};

struct Room {
    _kept: tempfile::TempDir,
    at: PathBuf,
}

fn room() -> Room {
    let kept = tempfile::tempdir().unwrap();
    let at = kept.path().join("watched");
    fs::create_dir(&at).unwrap();
    Room { _kept: kept, at }
}

fn hearing(at: &Path, pace: Pace, noticed: bool) -> (Watch, Receiver<Heard>) {
    counting(at, pace, noticed, |_| true)
}

fn counting(
    at: &Path,
    pace: Pace,
    noticed: bool,
    counts: impl Fn(&Path) -> bool + Send + Sync + 'static,
) -> (Watch, Receiver<Heard>) {
    let (hears, heard) = channel();
    let watch = paced(
        at,
        pace,
        (|| true, move |_: &Path| noticed),
        counts,
        move |one| {
            let _ = hears.send(one);
        },
    )
    .unwrap();
    (watch, heard)
}

fn standing(heard: &Receiver<Heard>) {
    assert_eq!(heard.recv_timeout(LONG), Ok(Heard::Standing));
    quieted(heard);
}

/// Waits until it says nothing more: a late word of the system about what was there before is no news.
fn quieted(heard: &Receiver<Heard>) {
    while heard.recv_timeout(STILL).is_ok() {}
}

fn changed(heard: &Receiver<Heard>, what: &str) {
    assert_eq!(heard.recv_timeout(LONG), Ok(Heard::Changed), "{what}");
    quieted(heard);
}

fn every_change_is_heard(pace: Pace, noticed: bool) {
    let room = room();
    fs::create_dir(room.at.join("below")).unwrap();
    let (_watch, heard) = hearing(&room.at, pace, noticed);
    standing(&heard);

    let one = room.at.join("below").join("one.md");
    fs::write(&one, "one").unwrap();
    changed(&heard, "created");
    fs::write(&one, "one and more").unwrap();
    changed(&heard, "written");
    let two = room.at.join("two.md");
    fs::rename(&one, &two).unwrap();
    changed(&heard, "renamed");
    fs::remove_file(&two).unwrap();
    changed(&heard, "deleted");
    fs::create_dir(room.at.join("new")).unwrap();
    changed(&heard, "a folder created");
    fs::write(room.at.join("new").join("three.md"), "three").unwrap();
    changed(&heard, "created in a folder made later");
}

#[test]
fn every_change_is_heard_from_the_system() {
    every_change_is_heard(TOLD_ONLY, true);
}

#[test]
fn every_change_is_heard_by_looking() {
    every_change_is_heard(QUICK, false);
}

#[test]
fn nothing_is_heard_while_nothing_changes_nor_when_it_is_only_read() {
    for (pace, noticed) in [(TOLD_ONLY, true), (QUICK, false)] {
        let room = room();
        let one = room.at.join("one.md");
        fs::write(&one, "one").unwrap();
        let (_watch, heard) = hearing(&room.at, pace, noticed);
        standing(&heard);
        assert_eq!(fs::read_to_string(&one).unwrap(), "one");
        assert_eq!(fs::read_dir(&room.at).unwrap().count(), 1);
        assert!(heard.recv_timeout(STILL).is_err());
    }
}

#[test]
fn many_changes_at_once_are_told_once() {
    for (pace, noticed) in [(TOLD_ONLY, true), (QUICK, false)] {
        let pace = Pace {
            calm: Duration::from_secs(1),
            longest: LONG,
            ..pace
        };
        let room = room();
        let (_watch, heard) = hearing(&room.at, pace, noticed);
        assert_eq!(heard.recv_timeout(LONG), Ok(Heard::Standing));
        while heard.recv_timeout(Duration::from_secs(2)).is_ok() {}
        for one in 0..200 {
            fs::write(room.at.join(format!("{one}.md")), "one").unwrap();
        }
        assert_eq!(heard.recv_timeout(LONG), Ok(Heard::Changed));
        assert!(heard.recv_timeout(Duration::from_secs(2)).is_err());
    }
}

#[test]
fn what_does_not_count_is_never_heard_nor_what_lies_below_it() {
    for (pace, noticed) in [(TOLD_ONLY, true), (QUICK, false)] {
        let room = room();
        let shut = room.at.join("shut");
        fs::create_dir(&shut).unwrap();
        let (_watch, heard) = counting(&room.at, pace, noticed, |inside| {
            inside.file_name().is_none_or(|name| name != "shut")
        });
        standing(&heard);
        fs::write(shut.join("key"), "one").unwrap();
        fs::write(shut.join("key"), "another").unwrap();
        fs::remove_file(shut.join("key")).unwrap();
        assert!(heard.recv_timeout(STILL).is_err());
        fs::write(room.at.join("open.md"), "open").unwrap();
        changed(&heard, "what counts");
    }
}

#[test]
fn a_folder_that_goes_and_comes_back_is_heard_again() {
    for (pace, noticed) in [(TOLD_ONLY, true), (QUICK, false)] {
        let room = room();
        let (_watch, heard) = hearing(&room.at, pace, noticed);
        standing(&heard);
        fs::remove_dir_all(&room.at).unwrap();
        changed(&heard, "gone");
        fs::create_dir(&room.at).unwrap();
        changed(&heard, "back");
        fs::write(room.at.join("one.md"), "one").unwrap();
        changed(&heard, "created once back");
    }
}

#[test]
fn a_folder_that_is_not_there_yet_stands_once_it_is() {
    let room = room();
    let later = room.at.join("later");
    let (_watch, heard) = hearing(&later, TOLD_ONLY, true);
    assert!(heard.recv_timeout(STILL).is_err());
    fs::create_dir(&later).unwrap();
    standing(&heard);
    fs::write(later.join("one.md"), "one").unwrap();
    changed(&heard, "created");
}

#[test]
fn nothing_is_heard_once_it_is_let_go() {
    for (pace, noticed) in [(TOLD_ONLY, true), (QUICK, false)] {
        let room = room();
        let (watch, heard) = hearing(&room.at, pace, noticed);
        standing(&heard);
        drop(watch);
        fs::write(room.at.join("one.md"), "one").unwrap();
        assert_eq!(
            heard.recv_timeout(LONG),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected)
        );
    }
}

fn ear(real: &Path) -> (Ear, Receiver<Said>) {
    let (says, said) = channel();
    let ear = Ear {
        real: real.to_path_buf(),
        counts: Arc::new(|_: &Path| true),
        waiting: Arc::default(),
        says,
    };
    (ear, said)
}

#[test]
fn a_system_that_lost_count_stirs_and_one_that_gives_up_falls() {
    let (ear, said) = ear(Path::new("watched"));
    ear.hears(Ok(
        Event::new(EventKind::Other).set_flag(notify::event::Flag::Rescan)
    ));
    assert!(matches!(said.try_recv(), Ok(Said::Stirred)));
    ear.hears(Err(notify::Error::new(ErrorKind::MaxFilesWatch)));
    assert!(matches!(said.try_recv(), Ok(Said::Fell)));
    ear.waiting.store(false, Ordering::Release);
    ear.hears(Err(notify::Error::path_not_found()));
    assert!(matches!(said.try_recv(), Ok(Said::Stirred)));
}

#[test]
fn a_thousand_words_of_the_system_send_one() {
    let (ear, said) = ear(Path::new("watched"));
    let created = EventKind::Create(notify::event::CreateKind::Any);
    for one in 0..1000 {
        ear.hears(Ok(
            Event::new(created).add_path(format!("watched/{one}").into())
        ));
    }
    assert_eq!(said.try_iter().count(), 1);
}

#[test]
fn it_is_told_after_a_calm_or_after_the_longest_wait() {
    let began = Instant::now();
    let after = |ms: u64| began + Duration::from_millis(ms);
    let mut stir = Stir::default();
    assert_eq!(stir.told_at(&QUICK), None);
    stir.stirred(began);
    assert_eq!(stir.told_at(&QUICK), Some(after(100)));
    stir.stirred(after(90));
    assert_eq!(stir.told_at(&QUICK), Some(after(190)));
    stir.stirred(after(390));
    assert_eq!(stir.told_at(&QUICK), Some(after(400)));
}

#[test]
fn a_slow_folder_is_looked_at_less_often() {
    let secs = Duration::from_secs;
    let next = |noticed, took| PACE.next_look(noticed, took);
    assert_eq!(next(false, Duration::from_millis(50)), secs(30));
    assert_eq!(next(false, secs(2)), secs(200));
    assert_eq!(next(false, secs(20)), secs(600));
    assert_eq!(next(false, secs(120)), secs(1200));
    assert_eq!(next(true, Duration::from_millis(50)), secs(600));
}

#[test]
fn the_print_sees_names_sizes_and_dates_and_a_folder_that_is_not_there_has_none() {
    let room = room();
    let (hashes, over) = (RandomState::new(), AtomicBool::new(false));
    let print = |at: &Path| super::print(at, &|_| true, &hashes, &over);
    let empty = print(&room.at);
    let one = room.at.join("one.md");
    fs::write(&one, "one").unwrap();
    let written = print(&room.at);
    assert_ne!(empty, written);
    assert_eq!(written, print(&room.at));
    let dated = std::time::UNIX_EPOCH + Duration::from_secs(1_000_000);
    fs::File::options()
        .write(true)
        .open(&one)
        .unwrap()
        .set_modified(dated)
        .unwrap();
    assert_ne!(written, print(&room.at));
    fs::remove_file(&one).unwrap();
    assert_eq!(empty, print(&room.at));
    assert_eq!(print(&room.at.join("nowhere")), None);
}

#[test]
fn another_index_is_another_folder_only_where_the_system_gives_notice() {
    let which = |twin: Option<&str>| Which {
        real: "watched".into(),
        twin: twin.map(str::to_owned),
    };
    let one = which(Some("1:1"));
    assert!(!one.same(&which(Some("1:2")), true));
    assert!(one.same(&which(Some("1:2")), false));
    assert!(one.same(&which(None), true));
    let elsewhere = Which {
        real: "other".into(),
        twin: None,
    };
    assert!(!one.same(&elsewhere, false));
}

#[test]
fn a_system_that_gives_up_many_times_is_looked_at_once() {
    let room = room();
    let looks = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    fs::write(room.at.join("one.md"), "one").unwrap();
    let seen = looks.clone();
    let (watch, heard) = counting(&room.at, TOLD_ONLY, true, move |_| {
        seen.fetch_add(1, Ordering::AcqRel);
        true
    });
    standing(&heard);
    let before = looks.load(Ordering::Acquire);
    for _ in 0..100 {
        watch.says.send(Said::Fell).unwrap();
    }
    quieted(&heard);
    assert_eq!(looks.load(Ordering::Acquire), before + 1);
}

#[test]
fn while_it_may_not_look_it_touches_nothing_and_hears_later_what_came_meanwhile() {
    let room = room();
    let may = std::sync::Arc::new(AtomicBool::new(true));
    let (hears, heard) = channel();
    let asks = may.clone();
    let _watch = paced(
        &room.at,
        QUICK,
        (
            move || asks.load(std::sync::atomic::Ordering::Acquire),
            |_: &Path| false,
        ),
        |_| true,
        move |one| {
            let _ = hears.send(one);
        },
    )
    .unwrap();
    standing(&heard);

    may.store(false, std::sync::atomic::Ordering::Release);
    std::thread::sleep(STILL);
    fs::write(room.at.join("one.md"), "one").unwrap();
    assert!(heard.recv_timeout(STILL).is_err());
    may.store(true, std::sync::atomic::Ordering::Release);
    changed(&heard, "written while it might not look");
}

#[test]
fn what_the_system_told_is_not_told_again_by_the_next_looks() {
    let room = room();
    let looks_too = Pace {
        slowest: Duration::from_millis(1500),
        same: Duration::from_millis(1500),
        ..TOLD_ONLY
    };
    let (_watch, heard) = hearing(&room.at, looks_too, true);
    standing(&heard);
    let again = || {
        let first = heard.recv_timeout(LONG);
        let next = heard.recv_timeout(Duration::from_secs(5));
        (first, next.is_ok())
    };
    fs::write(room.at.join("one.md"), "one").unwrap();
    assert_eq!(again(), (Ok(Heard::Changed), false), "written");
    fs::remove_dir_all(&room.at).unwrap();
    assert_eq!(again(), (Ok(Heard::Changed), false), "gone");
}
