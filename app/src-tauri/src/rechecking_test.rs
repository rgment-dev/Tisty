use tisty_core::event::{DeviceId, TaskAdd};
use tisty_core::{Error, Op, Store, cache};
use ulid::Ulid;

use super::*;

const NOON: i64 = 1_800_000_000;

struct Room {
    _tmp: tempfile::TempDir,
    paths: Paths,
}

fn opened() -> Room {
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::new(tmp.path().join("data"), tmp.path().join("config"));
    let mut store = Store::open(paths.store(), DeviceId("dev_a".into())).unwrap();
    store
        .append(Op::TaskAdd {
            id: Ulid::generate(),
            d: TaskAdd::new("write the report", "a0"),
        })
        .unwrap();
    cache::project(&paths.store(), paths.cache()).unwrap();
    Room { _tmp: tmp, paths }
}

fn harmed(paths: &Paths) -> Vec<u8> {
    let whole = std::fs::read(live(paths)).unwrap();
    let mut bytes = whole.clone();
    bytes[..40].fill(0);
    std::fs::write(live(paths), bytes).unwrap();
    whole
}

fn live(paths: &Paths) -> PathBuf {
    paths.store().join("dev_a").join("active.tisty")
}

#[test]
fn a_whole_history_is_read_once_a_day_and_no_more() {
    let room = opened();
    assert!(!damaged_today(&room.paths, NOON, || {}));
    harmed(&room.paths);

    assert!(!damaged_today(&room.paths, NOON + A_DAY - 1, || {}));
    assert!(damaged_today(&room.paths, NOON + A_DAY, || {}));
}

#[test]
fn a_damaged_history_is_looked_at_again_until_tisty_leaves() {
    let room = opened();
    harmed(&room.paths);

    assert!(damaged_today(&room.paths, NOON, || {}));
    assert!(damaged_today(&room.paths, NOON + 60, || {}));
}

#[test]
fn a_history_that_cannot_be_told_is_looked_at_again_the_same_day() {
    let room = opened();
    let at = live(&room.paths);
    let away = at.with_file_name("000002.tisty");
    std::fs::rename(&at, &away).unwrap();
    assert!(!damaged_today(&room.paths, NOON, || {}));
    std::fs::rename(&away, &at).unwrap();
    harmed(&room.paths);

    assert!(damaged_today(&room.paths, NOON + 60, || {}));
}

#[test]
fn a_clock_set_back_does_not_put_the_reading_off() {
    assert!(due(None, NOON));
    assert!(!due(Some(NOON), NOON));
    assert!(due(Some(NOON + 60), NOON));
}

#[test]
fn leaving_with_damage_found_makes_the_next_opening_say_it_and_never_loops() {
    let room = opened();
    let found = Damaged::default();
    assert!(!found.shut(), "nothing was found");
    harmed(&room.paths);
    cache::project(&room.paths.store(), room.paths.cache()).unwrap();
    let _ = found.0.set(room.paths.clone());

    assert!(found.shut());

    let opening = cache::project(&room.paths.store(), room.paths.cache());
    assert!(matches!(opening, Err(Error::MalformedEvent { .. })));
    assert!(!damaged_today(&room.paths, now(), || {}));
}

#[test]
fn a_history_mended_since_leaves_as_any_other() {
    let room = opened();
    let whole = harmed(&room.paths);
    let found = Damaged::default();
    let _ = found.0.set(room.paths.clone());
    std::fs::write(live(&room.paths), whole).unwrap();

    assert!(!found.shut());

    let (_, read) = cache::project_telling(&room.paths.store(), room.paths.cache()).unwrap();
    assert_eq!(read, cache::Read::Fresh);
}

#[test]
fn leaving_books_the_reminders_before_it_lets_the_cache_go() {
    let here = include_str!("desktop.rs");
    let booked = here.find("book_before_leaving(").unwrap();
    assert!(booked < here.find(".shut()").unwrap());
}
