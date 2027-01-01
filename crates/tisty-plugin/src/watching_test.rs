use super::*;
use crate::bridge::METHODS;
use crate::family::doors;

#[test]
fn what_leaves_tisty_asks_or_changes_something_is_never_watched() {
    for name in [
        "network.fetch",
        "processes.run",
        "processes.keep",
        "platform.listWsl",
        "linked.get",
        "linked.list",
        "files.list",
        "files.read",
        "history.compare",
        "tasks.create",
        "docs.update",
        "store.set",
        "sync.run",
        "live.watch",
        "live.drop",
        "live.changed",
        "agents.list",
        "nothing.there",
        "",
    ] {
        assert!(!may_be_watched(name), "{name}");
    }
}

#[test]
fn every_read_of_the_next_minor_is_watched_without_being_named() {
    let reads = doors().filter(|one| one.does == Does::Reads);
    for door in reads.filter(|one| !one.outside && !one.name.starts_with("live.")) {
        let watched = watched(Method::Next(door)).unwrap();
        assert!(door.name.starts_with(watched.wakes[0]), "{}", door.name);
        assert!(may_be_watched(door.name), "{}", door.name);
    }
}

#[test]
fn what_waits_is_read_again_when_a_mirror_moves() {
    let wakes = |name: &str| watched(Method::Next(crate::family::door(name).unwrap()));
    assert!(wakes("reviews.list").unwrap().wakes.contains(&MIRROR));
    assert!(!wakes("reviews.outcome").unwrap().wakes.contains(&MIRROR));
}

#[test]
fn no_call_that_goes_away_is_watched() {
    for one in crate::going::CALLS {
        assert!(!may_be_watched(one.name), "{}", one.name);
    }
}

#[test]
fn what_is_watched_of_the_first_minor_only_reads() {
    let found: Vec<&str> = METHODS
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| may_be_watched(name))
        .collect();
    assert_eq!(found.len(), 19, "{found:?}");
    let reads = ["get", "list", "search", "draw", "check"];
    for name in found {
        let word = name.split_once('.').unwrap().1;
        assert!(reads.iter().any(|one| word.starts_with(one)), "{name}");
    }
}
