use tisty_core::Paths;
use tisty_core::event::TaskAdd;
use ulid::Ulid;

use super::*;

fn paths_in(room: &tempfile::TempDir) -> Paths {
    Paths::new(room.path().join("data"), room.path().join("config"))
}

fn titles(desk: &Ledger) -> Vec<String> {
    let mut all: Vec<String> = desk
        .state()
        .tasks
        .values()
        .map(|task| task.title.clone())
        .collect();
    all.sort();
    all
}

fn add(title: &str) -> Op {
    Op::TaskAdd {
        id: Ulid::generate(),
        d: TaskAdd::new(title, "a0"),
    }
}

#[test]
fn what_one_ledger_commits_a_second_one_opened_later_sees() {
    let room = tempfile::tempdir().unwrap();
    let mut first = Ledger::open(paths_in(&room)).unwrap();
    first
        .commit_all(vec![add("write the report"), add("call the bank")])
        .unwrap();

    let second = Ledger::open(paths_in(&room)).unwrap();

    assert_eq!(titles(&second), ["call the bank", "write the report"]);
    assert_eq!(second.config().device_id, first.config().device_id);
}

#[test]
fn a_ledger_that_commits_sees_its_own_change_at_once() {
    let room = tempfile::tempdir().unwrap();
    let mut desk = Ledger::open(paths_in(&room)).unwrap();

    desk.commit_all(vec![add("write the report")]).unwrap();

    assert_eq!(titles(&desk), ["write the report"]);
    assert!(!desk.stale());
}

#[test]
fn reloading_with_nothing_changed_says_so() {
    let room = tempfile::tempdir().unwrap();
    let mut desk = Ledger::open(paths_in(&room)).unwrap();
    desk.commit_all(vec![add("write the report")]).unwrap();

    assert!(!desk.reload().unwrap());
}

#[test]
fn reloading_after_another_ledger_wrote_picks_up_its_change() {
    let room = tempfile::tempdir().unwrap();
    let mut watcher = Ledger::open(paths_in(&room)).unwrap();
    let mut writer = Ledger::open(paths_in(&room)).unwrap();
    writer.commit_all(vec![add("call the bank")]).unwrap();
    assert!(titles(&watcher).is_empty());

    assert!(watcher.reload().unwrap());

    assert_eq!(titles(&watcher), ["call the bank"]);
    assert!(!watcher.reload().unwrap());
}

#[test]
fn every_commit_counts_as_one_write() {
    let room = tempfile::tempdir().unwrap();
    let mut desk = Ledger::open(paths_in(&room)).unwrap();
    assert_eq!(desk.writes(), 0);

    desk.commit(add("one")).unwrap();
    desk.commit_all(vec![add("two"), add("three")]).unwrap();

    assert_eq!(desk.writes(), 2);
    assert_eq!(titles(&desk), ["one", "three", "two"]);
}

#[test]
fn a_clean_store_has_nothing_set_aside_to_tell() {
    let room = tempfile::tempdir().unwrap();
    let mut desk = Ledger::open(paths_in(&room)).unwrap();

    assert!(!desk.set_aside_told());
}

#[test]
fn the_config_can_be_changed_in_place() {
    let room = tempfile::tempdir().unwrap();
    let mut desk = Ledger::open(paths_in(&room)).unwrap();

    desk.config_mut().called = Some("Desk".to_string());

    assert_eq!(desk.config().called.as_deref(), Some("Desk"));
}

fn whole(paths: &Paths) -> State {
    State::replay(&tisty_core::store::read_all(paths.store()).unwrap())
}

/// A window that writes while a line of another computer lands, just before its own or just after.
fn both_at_once(theirs_first: bool) -> (tempfile::TempDir, Paths, Ledger) {
    let room = tempfile::tempdir().unwrap();
    let paths = paths_in(&room);
    let other = tisty_core::DeviceId("dev_b".into());
    let mut theirs = Store::open(paths.store(), other).unwrap();
    theirs.append(add("from before")).unwrap();
    let mut desk = Ledger::open(paths.clone()).unwrap();
    desk.commit(add("mine")).unwrap();

    desk.behind |= desk.stale();
    let mut lands = || theirs.append(add("landed meanwhile")).unwrap();
    if theirs_first {
        lands();
    }
    let event = desk.store.write_one(add("mine, meanwhile")).unwrap();
    if !theirs_first {
        lands();
    }
    desk.written(std::slice::from_ref(&event));
    (room, paths, desk)
}

#[test]
fn what_another_computer_writes_during_a_write_reaches_the_window() {
    for theirs_first in [true, false] {
        let (_room, paths, mut desk) = both_at_once(theirs_first);

        assert!(desk.stale(), "the window took it for read");
        desk.reload().unwrap();

        assert_eq!(*desk.state(), whole(&paths));
    }
}

#[test]
fn what_another_computer_writes_during_a_write_is_there_after_restarting() {
    for theirs_first in [true, false] {
        let (_room, paths, desk) = both_at_once(theirs_first);
        drop(desk);

        let again = Ledger::open(paths.clone()).unwrap();

        assert_eq!(*again.state(), whole(&paths));
    }
}

#[test]
fn a_cache_older_than_the_window_is_never_called_current_by_a_write() {
    let room = tempfile::tempdir().unwrap();
    let paths = paths_in(&room);
    let other = tisty_core::DeviceId("dev_b".into());
    let mut theirs = Store::open(paths.store(), other).unwrap();
    theirs.append(add("from before")).unwrap();
    let mut desk = Ledger::open(paths.clone()).unwrap();
    desk.commit(add("mine")).unwrap();
    theirs.append(add("theirs")).unwrap();
    // As when the cache was busy: the window read their line and could not write it down.
    desk.state = whole(&paths);
    desk.print = tisty_core::cache::fingerprint(&paths.store());

    desk.commit(add("mine again")).unwrap();
    drop(desk);

    let again = Ledger::open(paths.clone()).unwrap();
    assert_eq!(*again.state(), whole(&paths));
}

#[test]
fn what_another_hand_wrote_first_in_the_same_folder_is_read_and_not_skipped() {
    let room = tempfile::tempdir().unwrap();
    let (at, kept) = (room.path().join("store"), room.path().join("cache"));
    let device = tisty_core::DeviceId("dev_a".into());
    let mut mine = Store::open(&at, device.clone()).unwrap();
    mine.append(add("first")).unwrap();
    let mut state = tisty_core::cache::project(&at, &kept).unwrap();
    let mut cache = Cache::open(&kept).unwrap();
    let was = tisty_core::cache::fingerprint(&at);

    Store::open(&at, device)
        .unwrap()
        .append(add("another hand"))
        .unwrap();
    let event = mine.append(add("mine")).unwrap();
    state.apply(&event);
    let mut behind = false;
    advanced(
        &mine,
        cache.as_mut(),
        &state,
        &[event],
        (&at, &was),
        &mut behind,
    );

    assert!(behind);
    let (seen, how) = tisty_core::cache::project_telling(&at, &kept).unwrap();
    assert_eq!(how, tisty_core::cache::Read::CaughtUp);
    assert_eq!(
        seen,
        State::replay(&tisty_core::store::read_all(&at).unwrap())
    );
}
