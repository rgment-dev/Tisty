use std::path::{Path, PathBuf};

use super::{History, looked_over};
use crate::cache::{self, Read};
use crate::event::{DeviceId, TaskAdd};
use crate::{Error, Op, Store};
use ulid::Ulid;

struct Room {
    _tmp: tempfile::TempDir,
    store: PathBuf,
    cache: PathBuf,
}

fn written() -> Room {
    let tmp = tempfile::tempdir().unwrap();
    let store = tmp.path().join("store");
    let mut one = Store::open(&store, DeviceId("dev_a".into())).unwrap();
    for title in ["write the report", "send it"] {
        one.append(Op::TaskAdd {
            id: Ulid::generate(),
            d: TaskAdd::new(title, "a0"),
        })
        .unwrap();
    }
    let cache = tmp.path().join("cache");
    cache::project(&store, &cache).unwrap();
    Room {
        _tmp: tmp,
        store,
        cache,
    }
}

fn live(store: &Path) -> PathBuf {
    store.join("dev_a").join("active.tisty")
}

fn rewritten(at: &Path, bytes: &[u8]) {
    let when = at.metadata().unwrap().modified().unwrap();
    std::fs::write(at, bytes).unwrap();
    let file = std::fs::File::options().write(true).open(at).unwrap();
    file.set_modified(when).unwrap();
}

fn zeroed(at: &Path) -> Vec<u8> {
    let whole = std::fs::read(at).unwrap();
    let mut harmed = whole.clone();
    harmed[..40].fill(0);
    rewritten(at, &harmed);
    whole
}

#[test]
fn a_line_that_no_longer_reads_is_found_though_its_file_keeps_length_and_date() {
    let room = written();
    zeroed(&live(&room.store));
    let (_, read) = cache::project_telling(&room.store, &room.cache).unwrap();
    assert_eq!(read, Read::Fresh, "the cache alone does not see it");

    assert_eq!(looked_over(&room.store, || {}), History::Damaged);

    cache::discard(&room.cache).unwrap();
    let opened = cache::project_telling(&room.store, &room.cache);
    assert!(matches!(opened, Err(Error::MalformedEvent { .. })));
}

#[test]
fn looking_at_a_whole_history_leaves_the_cache_answering_for_it() {
    let room = written();
    cache::rereads();

    let looked = looked_over(&room.store, || panic!("it read whole at once"));
    assert_eq!(looked, History::Whole);

    let (_, read) = cache::project_telling(&room.store, &room.cache).unwrap();
    assert_eq!(read, Read::Fresh);
    assert!(cache::rereads().is_empty());
}

#[test]
fn a_file_mended_or_grown_between_the_two_readings_is_not_damaged() {
    let room = written();
    let at = live(&room.store);
    let whole = zeroed(&at);
    let mended = looked_over(&room.store, || rewritten(&at, &whole));
    assert_eq!(mended, History::Whole);

    zeroed(&at);
    let grows = || {
        let more = [std::fs::read(&at).unwrap(), whole.clone()].concat();
        std::fs::write(&at, more).unwrap();
    };
    assert_eq!(looked_over(&room.store, grows), History::Unsure);
}

#[test]
fn a_line_cut_at_the_end_or_a_file_missing_is_not_damage() {
    let room = written();
    let at = live(&room.store);
    let whole = std::fs::read(&at).unwrap();
    std::fs::write(&at, &whole[..whole.len() - 20]).unwrap();
    assert_eq!(looked_over(&room.store, || {}), History::Unsure);

    std::fs::rename(&at, at.with_file_name("000002.tisty")).unwrap();
    assert_eq!(looked_over(&room.store, || {}), History::Unsure);
}
