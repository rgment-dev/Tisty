use super::*;
use crate::cache::step_in;
use crate::event::{LogAdd, TaskAdd, TaskPatch};
use crate::model::Reading;
use crate::store::{Store, read_all, read_tail};
use crate::{DeviceId, Error, Op};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::OpenOptions;
use std::io::Write;
use std::time::{Duration, Instant};
use ulid::Ulid;

const MINE: &str = "dev_a";
const THEIRS: &str = "dev_b";

struct Rig {
    tmp: tempfile::TempDir,
    root: PathBuf,
    shared: Ulid,
    other: Ulid,
}

fn added(id: Ulid, title: &str) -> Op {
    Op::TaskAdd {
        id,
        d: TaskAdd::new(title, "a0"),
    }
}

fn noted(id: Ulid) -> Op {
    Op::TaskLog {
        id,
        d: LogAdd::new(Ulid::generate(), "checked the numbers"),
    }
}

fn erased(id: Ulid) -> Op {
    Op::TaskDelete { id }
}

fn open(root: &Path, device: &str) -> Store {
    Store::open(root, DeviceId(device.into())).unwrap()
}

fn rig() -> Rig {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("store");
    let (shared, other) = (Ulid::generate(), Ulid::generate());
    open(&root, MINE)
        .append(added(shared, "water the plants"))
        .unwrap();
    open(&root, THEIRS)
        .append(added(other, &"sort the shelves ".repeat(20)))
        .unwrap();
    Rig {
        tmp,
        root,
        shared,
        other,
    }
}

impl Rig {
    fn store(&self) -> Store {
        open(&self.root, MINE)
    }

    fn warmed(&self) {
        let mut store = self.store();
        store.append_batch_last(vec![noted(self.shared)]).unwrap();
        assert_eq!(store.doubted(), Some(Doubt::First));
    }

    fn file(&self, device: &str) -> PathBuf {
        self.root.join(device).join("active.tisty")
    }

    fn mine(&self) -> Vec<u8> {
        std::fs::read(self.file(MINE)).unwrap()
    }

    fn theirs_at(&self, at: jiff::Timestamp, op: Op) -> Event {
        let event = Event::new(DeviceId(THEIRS.into()), at, op);
        open(&self.root, THEIRS).append_event(&event).unwrap();
        event
    }
}

fn hours(many: i64) -> jiff::Timestamp {
    jiff::Timestamp::now()
        .checked_add(jiff::SignedDuration::from_hours(many))
        .unwrap()
}

fn newest(root: &Path) -> jiff::Timestamp {
    read_all(root)
        .unwrap()
        .iter()
        .map(|one| one.timestamp)
        .max()
        .unwrap()
}

fn dated(at: &Path) -> std::time::SystemTime {
    std::fs::metadata(at).unwrap().modified().unwrap()
}

fn set_date(at: &Path, to: std::time::SystemTime) {
    OpenOptions::new()
        .write(true)
        .open(at)
        .unwrap()
        .set_modified(to)
        .unwrap();
}

fn garbled_in_place(at: &Path) -> (Vec<u8>, std::time::SystemTime) {
    let whole = std::fs::read(at).unwrap();
    let date = dated(at);
    let mut broken = whole.clone();
    broken[..40].fill(0);
    std::fs::write(at, &broken).unwrap();
    set_date(at, date);
    assert_eq!(std::fs::metadata(at).unwrap().len(), whole.len() as u64);
    assert_eq!(dated(at), date);
    (whole, date)
}

#[test]
fn the_first_checked_write_on_a_task_reads_everything_and_the_next_one_does_not() {
    let rig = rig();
    let mut store = rig.store();

    let first = store
        .append_batch_on(vec![noted(rig.shared)], rig.shared)
        .unwrap();
    assert_eq!(store.doubted(), Some(Doubt::First));
    let second = store
        .append_batch_on(vec![noted(rig.shared)], rig.shared)
        .unwrap();
    assert_eq!(store.doubted(), None);

    let kept = read_all(&rig.root).unwrap();
    for written in [first, second] {
        assert!(kept.contains(&written.unwrap()[0]));
    }
    assert_eq!(kept.len(), 4);
}

#[test]
fn the_first_write_with_nothing_to_check_reads_everything_and_the_next_one_does_not() {
    let rig = rig();
    let mut store = rig.store();

    let first = store.append_batch_last(vec![noted(rig.shared)]).unwrap();
    assert_eq!(store.doubted(), Some(Doubt::First));
    let second = store.append_batch_last(vec![noted(rig.shared)]).unwrap();
    assert_eq!(store.doubted(), None);

    let kept = read_all(&rig.root).unwrap();
    assert!(kept.contains(&first[0]));
    assert!(kept.contains(&second[0]));
    assert_eq!(kept.len(), 4);
}

type Checked = fn(&mut Store, Ulid) -> Option<Vec<Event>>;

const CHECKED: [Checked; 2] = [
    |store, id| store.append_batch_on(vec![noted(id)], id).unwrap(),
    |store, id| Some(store.append_batch_last(vec![noted(id)]).unwrap()),
];

#[test]
fn another_process_writes_while_the_first_checked_write_of_this_one_reads_everything() {
    for write in CHECKED {
        let rig = rig();
        let mut store = rig.store();
        let (root, other) = (rig.root.clone(), rig.other);
        step_in("whole", move || {
            open(&root, MINE).append(noted(other)).unwrap();
            step_in("whole", || {
                panic!("read whole again, now with the lock held")
            });
        });

        let written = write(&mut store, rig.shared).unwrap();

        let kept = read_all(&rig.root).unwrap();
        assert_eq!(kept.len(), 4);
        assert_eq!(kept.last(), Some(&written[0]));
    }
}

#[test]
fn a_line_met_halfway_before_the_lock_costs_no_whole_reading_once_it_is_held() {
    let rig = rig();
    rig.warmed();
    let mut store = rig.store();
    let line = line_of(MINE, jiff::Timestamp::now(), noted(rig.other));
    let (start, rest) = line.split_at(line.len() / 2);
    let more = |at: &Path, said: &str| {
        let mut file = OpenOptions::new().append(true).open(at).unwrap();
        file.write_all(said.as_bytes()).unwrap();
    };
    more(&rig.file(MINE), start);
    let (at, rest) = (rig.file(MINE), format!("{rest}\n"));
    step_in("cut", move || more(&at, &rest));
    step_in("held", || {
        step_in("whole", || panic!("read whole with the lock held"));
    });

    let written = store
        .append_batch_on(vec![noted(rig.shared)], rig.shared)
        .unwrap()
        .unwrap();

    assert_eq!(store.doubted(), None);
    let kept = read_all(&rig.root).unwrap();
    assert_eq!(kept.len(), 5);
    assert_eq!(kept.last(), Some(&written[0]));
}

#[test]
fn a_task_erased_while_the_first_checked_write_reads_everything_is_not_written_on() {
    let rig = rig();
    let mut store = rig.store();
    let (root, shared) = (rig.root.clone(), rig.shared);
    step_in("whole", move || {
        open(&root, MINE).append(erased(shared)).unwrap();
    });

    let written = store
        .append_batch_on(vec![noted(rig.shared)], rig.shared)
        .unwrap();

    assert!(written.is_none());
    assert_eq!(read_all(&rig.root).unwrap().len(), 3);
}

#[test]
fn a_task_another_device_erased_after_the_process_read_the_store_is_not_written_on() {
    let rig = rig();
    rig.warmed();
    let mut store = rig.store();
    open(&rig.root, THEIRS).append(erased(rig.shared)).unwrap();
    let before = rig.mine();

    for _ in 0..2 {
        let written = store
            .append_batch_on(vec![noted(rig.shared)], rig.shared)
            .unwrap();

        assert!(written.is_none());
        assert_eq!(store.doubted(), Some(Doubt::Erased));
        assert_eq!(rig.mine(), before);
    }
}

#[test]
fn a_task_erased_once_the_lock_is_held_is_not_written_on() {
    let rig = rig();
    rig.warmed();
    let mut store = rig.store();
    let (root, shared) = (rig.root.clone(), rig.shared);
    let before = rig.mine();
    step_in("held", move || {
        open(&root, THEIRS).append(erased(shared)).unwrap();
    });

    let written = store
        .append_batch_on(vec![noted(rig.shared)], rig.shared)
        .unwrap();

    assert!(written.is_none());
    assert_eq!(store.doubted(), Some(Doubt::Erased));
    assert_eq!(rig.mine(), before);
}

#[test]
fn a_task_erased_before_the_store_was_opened_is_not_written_on() {
    let rig = rig();
    rig.warmed();
    open(&rig.root, THEIRS).append(erased(rig.shared)).unwrap();
    let mut store = rig.store();
    let before = rig.mine();

    let written = store
        .append_batch_on(vec![noted(rig.shared)], rig.shared)
        .unwrap();

    assert!(written.is_none());
    assert_eq!(store.doubted(), Some(Doubt::Erased));
    assert_eq!(rig.mine(), before);
}

#[test]
fn another_device_writing_once_the_lock_is_held_costs_no_whole_reading() {
    let rig = rig();
    rig.warmed();
    let mut store = rig.store();
    let (root, other) = (rig.root.clone(), rig.other);
    step_in("held", move || {
        open(&root, THEIRS).append(noted(other)).unwrap();
    });

    let written = store
        .append_batch_on(vec![noted(rig.shared)], rig.shared)
        .unwrap()
        .unwrap();

    assert_eq!(store.doubted(), None);
    let kept = read_all(&rig.root).unwrap();
    let theirs = kept
        .iter()
        .rfind(|one| one.device.0 == THEIRS)
        .unwrap()
        .timestamp;
    assert!(written[0].timestamp > theirs);
    assert_eq!(kept.last(), Some(&written[0]));
}

fn rewritten(rig: &Rig, line: String) {
    let at = rig.file(THEIRS);
    let date = dated(&at);
    let length = std::fs::metadata(&at).unwrap().len() as usize;
    assert!(line.len() < length);
    let padded = format!("{line:<width$}\n", width = length - 1);
    std::fs::write(&at, padded).unwrap();
    set_date(&at, date + Duration::from_secs(5));
    assert_eq!(std::fs::metadata(&at).unwrap().len() as usize, length);
}

#[test]
fn a_file_written_over_at_the_same_length_is_read_whole() {
    let rig = rig();
    rig.warmed();
    let mut store = rig.store();
    let event = Event::new(
        DeviceId(THEIRS.into()),
        jiff::Timestamp::now(),
        added(rig.other, "sweep"),
    );
    rewritten(&rig, serde_json::to_string(&event).unwrap());

    let written = store
        .append_batch_on(vec![noted(rig.shared)], rig.shared)
        .unwrap();

    assert_eq!(store.doubted(), Some(Doubt::Rewritten));
    assert!(written.is_some());
}

#[test]
fn an_erasure_written_over_another_line_at_the_same_length_is_heard() {
    let rig = rig();
    rig.warmed();
    let mut store = rig.store();
    let event = Event::new(
        DeviceId(THEIRS.into()),
        jiff::Timestamp::now(),
        erased(rig.shared),
    );
    rewritten(&rig, serde_json::to_string(&event).unwrap());
    let before = rig.mine();

    let written = store
        .append_batch_on(vec![noted(rig.shared)], rig.shared)
        .unwrap();

    assert_eq!(store.doubted(), Some(Doubt::Rewritten));
    assert!(written.is_none());
    assert_eq!(rig.mine(), before);
}

#[test]
fn an_erasure_found_in_a_rewritten_file_is_remembered_by_every_later_write() {
    let rig = rig();
    rig.warmed();
    let mut store = rig.store();
    let event = Event::new(
        DeviceId(THEIRS.into()),
        jiff::Timestamp::now(),
        erased(rig.shared),
    );
    rewritten(&rig, serde_json::to_string(&event).unwrap());
    let before = rig.mine();
    let refuses = |store: &mut Store, why: Doubt| {
        let written = store
            .append_batch_on(vec![noted(rig.shared)], rig.shared)
            .unwrap();
        assert!(written.is_none(), "{why:?}");
        assert_eq!(store.doubted(), Some(why));
        assert_eq!(rig.mine(), before);
    };

    refuses(&mut store, Doubt::Rewritten);
    refuses(&mut store, Doubt::Erased);
    refuses(&mut store, Doubt::Erased);
    refuses(&mut rig.store(), Doubt::Erased);
    as_another_process(&rig.root);
    refuses(&mut store, Doubt::First);
}

#[test]
fn two_writes_in_a_row_land_after_an_event_rewritten_an_hour_ahead() {
    let rig = rig();
    rig.warmed();
    let mut store = rig.store();
    let ahead = hours(1);
    let event = Event::new(DeviceId(THEIRS.into()), ahead, noted(rig.other));
    rewritten(&rig, serde_json::to_string(&event).unwrap());

    for why in [Some(Doubt::Rewritten), None] {
        let before = newest(&rig.root);
        assert!(before >= ahead);

        let written = store.append_batch_last(vec![noted(rig.shared)]).unwrap();

        assert_eq!(store.doubted(), why);
        assert!(written[0].timestamp > before);
    }
}

#[test]
fn a_longer_file_that_diverges_where_a_line_used_to_end_is_read_whole() {
    let rig = rig();
    rig.warmed();
    let mut store = rig.store();
    let at = rig.file(THEIRS);
    let old = std::fs::metadata(&at).unwrap().len() as usize;
    let line = |op| {
        let event = Event::new(DeviceId(THEIRS.into()), jiff::Timestamp::now(), op);
        serde_json::to_string(&event).unwrap()
    };
    let gone = line(erased(rig.shared));
    assert!(gone.len() < old);
    let grown = format!(
        "{gone:<width$}\n{}\n",
        line(noted(rig.other)),
        width = old - 1
    );
    std::fs::write(&at, &grown).unwrap();
    assert!(grown.len() > old);
    assert_eq!(grown.as_bytes()[old - 1], b'\n');
    let before = rig.mine();

    for why in [Doubt::Rewritten, Doubt::Erased] {
        let written = store
            .append_batch_on(vec![noted(rig.shared)], rig.shared)
            .unwrap();

        assert!(written.is_none());
        assert_eq!(store.doubted(), Some(why));
        assert_eq!(rig.mine(), before);
    }
}

#[test]
fn an_erasure_rotated_away_between_the_measure_and_the_reading_is_heard() {
    let rig = rig();
    rig.warmed();
    let mut store = rig.store();
    let live = rig.file(THEIRS);
    open(&rig.root, THEIRS).append(erased(rig.shared)).unwrap();
    let measured = std::fs::metadata(&live).unwrap().len();
    let closed = rig.root.join(THEIRS).join("000001.tisty");
    let root = rig.root.clone();
    let before = rig.mine();
    let rotated = move || {
        std::fs::rename(&live, closed).unwrap();
        open(&root, THEIRS).append(noted(Ulid::generate())).unwrap();
        assert!(std::fs::metadata(&live).unwrap().len() < measured);
    };
    // This device's own file is read first.
    step_in("measured", || step_in("measured", rotated));

    let written = store
        .append_batch_on(vec![noted(rig.shared)], rig.shared)
        .unwrap();

    assert!(written.is_none());
    assert_eq!(store.doubted(), Some(Doubt::Rewritten));
    assert_eq!(rig.mine(), before);
}

fn a_closed_segment_without_a_seal(rig: &Rig) -> PathBuf {
    let closed = rig.root.join(THEIRS).join("000001.tisty");
    std::fs::rename(rig.file(THEIRS), &closed).unwrap();
    closed.with_extension("count")
}

fn refused_as_a_whole_reading_refuses(rig: &Rig, store: &mut Store, why: Doubt) {
    let before = rig.mine();
    let whole = read_all(&rig.root).unwrap_err();
    assert!(matches!(whole, Error::TruncatedSegment { .. }), "{whole:?}");
    for (checked, why) in [(true, why), (false, Doubt::First)] {
        let refused = match checked {
            true => store
                .append_batch_on(vec![noted(rig.shared)], rig.shared)
                .map(|_| ()),
            false => store.append_batch_last(vec![noted(rig.shared)]).map(|_| ()),
        }
        .unwrap_err();

        assert_eq!(format!("{refused:?}"), format!("{whole:?}"));
        assert_eq!(store.doubted(), Some(why));
        assert_eq!(rig.mine(), before);
    }
}

#[test]
fn a_count_that_arrives_beside_a_read_segment_and_disagrees_is_heard() {
    let rig = rig();
    let count = a_closed_segment_without_a_seal(&rig);
    rig.warmed();
    let mut store = rig.store();
    std::fs::write(count, "7").unwrap();

    refused_as_a_whole_reading_refuses(&rig, &mut store, Doubt::Files);
}

#[test]
fn a_count_that_changes_beside_a_read_segment_is_heard() {
    let rig = rig();
    let count = a_closed_segment_without_a_seal(&rig);
    std::fs::write(&count, "1").unwrap();
    rig.warmed();
    let mut store = rig.store();
    let date = dated(&count);
    std::fs::write(&count, "7").unwrap();
    set_date(&count, date + Duration::from_secs(5));

    refused_as_a_whole_reading_refuses(&rig, &mut store, Doubt::Rewritten);
}

#[test]
fn a_task_whose_erasure_did_not_stand_is_still_written_on() {
    let rig = rig();
    let story = Op::TaskUpdate {
        id: rig.shared,
        d: TaskPatch {
            read_as: Some(Some(Reading::Story)),
            ..Default::default()
        },
    };
    let done = Op::TaskDone {
        id: rig.shared,
        filled: false,
    };
    for op in [done, story] {
        rig.store().append(op).unwrap();
    }
    rig.warmed();
    open(&rig.root, THEIRS).append(erased(rig.shared)).unwrap();
    let mut store = rig.store();

    for _ in 0..2 {
        let before = newest(&rig.root);
        let written = store
            .append_batch_on(vec![noted(rig.shared)], rig.shared)
            .unwrap()
            .unwrap();

        assert_eq!(store.doubted(), Some(Doubt::Erased));
        assert!(written[0].timestamp > before);
    }
}

#[test]
fn a_file_that_went_away_has_everything_read_again() {
    let rig = rig();
    rig.warmed();
    let mut store = rig.store();
    std::fs::remove_file(rig.file(THEIRS)).unwrap();

    let written = store
        .append_batch_on(vec![noted(rig.shared)], rig.shared)
        .unwrap();

    assert_eq!(store.doubted(), Some(Doubt::Files));
    assert!(written.is_some());
}

#[test]
fn a_new_tail_that_cannot_be_parsed_fails_the_write_as_a_whole_reading_would() {
    for checked in [true, false] {
        let rig = rig();
        rig.warmed();
        let mut store = rig.store();
        OpenOptions::new()
            .append(true)
            .open(rig.file(THEIRS))
            .unwrap()
            .write_all(b"not an event at all\n")
            .unwrap();
        let before = rig.mine();

        let refused = match checked {
            true => store
                .append_batch_on(vec![noted(rig.shared)], rig.shared)
                .map(|_| ()),
            false => store.append_batch_last(vec![noted(rig.shared)]).map(|_| ()),
        }
        .unwrap_err();

        let whole = read_all(&rig.root).unwrap_err();
        assert!(
            matches!(refused, Error::MalformedEvent { .. }),
            "{refused:?}"
        );
        assert_eq!(format!("{refused:?}"), format!("{whole:?}"));
        assert_eq!(store.doubted(), Some(Doubt::Unread));
        assert_eq!(rig.mine(), before);
    }
}

#[test]
fn a_segment_that_cannot_be_read_fails_the_write_and_nothing_is_written() {
    for checked in [true, false] {
        let rig = rig();
        rig.warmed();
        let mut store = rig.store();
        std::fs::create_dir(rig.root.join(THEIRS).join("000001.tisty")).unwrap();
        let before = rig.mine();

        let refused = match checked {
            true => store
                .append_batch_on(vec![noted(rig.shared)], rig.shared)
                .map(|_| ()),
            false => store.append_batch_last(vec![noted(rig.shared)]).map(|_| ()),
        };

        assert!(refused.is_err());
        assert!(read_all(&rig.root).is_err());
        assert!(store.doubted().is_some());
        assert_eq!(rig.mine(), before);
    }
}

#[test]
fn an_erasure_followed_by_a_rotation_with_no_new_live_file_is_heard() {
    let rig = rig();
    rig.warmed();
    let mut store = rig.store();
    open(&rig.root, THEIRS).append(erased(rig.shared)).unwrap();
    std::fs::rename(rig.file(THEIRS), rig.root.join(THEIRS).join("000001.tisty")).unwrap();
    let before = rig.mine();

    let written = store
        .append_batch_on(vec![noted(rig.shared)], rig.shared)
        .unwrap();

    assert!(written.is_none());
    assert_eq!(store.doubted(), Some(Doubt::Files));
    assert_eq!(rig.mine(), before);
}

fn stamped_after_everything(already_read: bool) {
    for checked in [true, false] {
        let rig = rig();
        rig.warmed();
        let mut store = rig.store();
        let ahead = hours(1);
        rig.theirs_at(ahead, noted(rig.other));
        if already_read {
            let taken = store
                .append_batch_unless(vec![noted(rig.shared)], |_| true)
                .unwrap();
            assert!(taken.is_none());
        }
        let before = newest(&rig.root);
        assert_eq!(before, ahead);

        let written = match checked {
            true => store
                .append_batch_on(vec![noted(rig.shared)], rig.shared)
                .unwrap()
                .unwrap(),
            false => store.append_batch_last(vec![noted(rig.shared)]).unwrap(),
        };

        assert_eq!(store.doubted(), None, "checked: {checked}");
        assert!(written[0].timestamp > before, "checked: {checked}");
    }
}

#[test]
fn an_event_an_hour_ahead_already_read_is_still_written_after() {
    stamped_after_everything(true);
}

#[test]
fn an_event_an_hour_ahead_that_arrived_after_the_reading_is_still_written_after() {
    stamped_after_everything(false);
}

#[test]
fn a_new_event_older_than_what_was_read_is_written_after_everything_without_a_whole_reading() {
    let rig = rig();
    rig.warmed();
    let mut store = rig.store();
    rig.theirs_at(hours(-24), noted(rig.other));
    let before = newest(&rig.root);

    let written = store
        .append_batch_on(vec![noted(rig.shared)], rig.shared)
        .unwrap()
        .unwrap();

    assert_eq!(store.doubted(), None);
    assert!(written[0].timestamp > before);
    assert!(read_all(&rig.root).unwrap().contains(&written[0]));
}

const DAMAGED_DIR: &str = "TISTY_KNOWN_DAMAGED_DIR";
const DAMAGED_TASK: &str = "TISTY_KNOWN_DAMAGED_TASK";

#[test]
fn known_child_that_finds_the_damage() {
    let (Ok(dir), Ok(task)) = (std::env::var(DAMAGED_DIR), std::env::var(DAMAGED_TASK)) else {
        return;
    };
    let dir = PathBuf::from(dir);
    let id: Ulid = task.parse().unwrap();
    let mut store = open(&dir.join("store"), MINE);

    let refused = store.append_batch_on(vec![noted(id)], id);

    assert!(
        matches!(refused, Err(Error::MalformedEvent { .. })),
        "{refused:?}"
    );
    assert_eq!(store.doubted(), Some(Doubt::First));
    std::fs::write(dir.join("child_done"), "done").unwrap();
}

fn child(name: &str) -> std::process::Command {
    let mut command = std::process::Command::new(std::env::current_exe().unwrap());
    command.args([
        &format!("store::known::tests::{name}"),
        "--exact",
        "--nocapture",
        "--test-threads=1",
    ]);
    command
}

#[test]
fn damage_that_keeps_length_and_date_is_found_by_the_next_process_on_its_first_write() {
    let rig = rig();
    garbled_in_place(&rig.file(THEIRS));
    let before = rig.mine();

    let out = child("known_child_that_finds_the_damage")
        .env(DAMAGED_DIR, rig.tmp.path())
        .env(DAMAGED_TASK, rig.shared.to_string())
        .output()
        .unwrap();

    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(rig.tmp.path().join("child_done").exists(), "the child ran");
    assert_eq!(rig.mine(), before);
}

#[test]
fn a_first_reading_that_failed_is_done_whole_again_until_it_succeeds() {
    let rig = rig();
    let (whole, date) = garbled_in_place(&rig.file(THEIRS));
    let mut store = rig.store();
    let before = rig.mine();

    for _ in 0..2 {
        let refused = store.append_batch_on(vec![noted(rig.shared)], rig.shared);
        assert!(
            matches!(refused, Err(Error::MalformedEvent { .. })),
            "{refused:?}"
        );
        assert_eq!(store.doubted(), Some(Doubt::First));
        assert_eq!(rig.mine(), before);
    }

    std::fs::write(rig.file(THEIRS), whole).unwrap();
    set_date(&rig.file(THEIRS), date);
    let repaired = store
        .append_batch_on(vec![noted(rig.shared)], rig.shared)
        .unwrap();
    assert!(repaired.is_some());
    assert_eq!(store.doubted(), Some(Doubt::First));
    let after = store
        .append_batch_on(vec![noted(rig.shared)], rig.shared)
        .unwrap();
    assert!(after.is_some());
    assert_eq!(store.doubted(), None);
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % sides
    }
}

fn a_step(rig: &Rig, dice: &mut Dice) -> String {
    let device = match dice.roll(2) {
        0 => MINE,
        _ => THEIRS,
    };
    let kind = dice.roll(11);
    let id = match dice.roll(3) {
        0 => rig.other,
        _ => rig.shared,
    };
    match kind {
        0 => {
            open(&rig.root, device)
                .append(added(Ulid::generate(), "one more"))
                .unwrap();
        }
        1 | 2 => {
            open(&rig.root, device).append(noted(id)).unwrap();
        }
        3 => {
            open(&rig.root, device).append(erased(id)).unwrap();
        }
        4 => {
            rig.theirs_at(hours(1), noted(id));
        }
        5 => {
            rig.theirs_at(hours(-1), noted(id));
        }
        6 => {
            rig.theirs_at(hours(-1), erased(id));
        }
        7 => {
            let live = rig.file(THEIRS);
            if live.exists() {
                let closed = (1..)
                    .map(|n| rig.root.join(THEIRS).join(format!("{n:06}.tisty")))
                    .find(|at| !at.exists())
                    .unwrap();
                std::fs::rename(live, closed).unwrap();
            }
        }
        8 => as_another_process(&rig.root),
        kind => {
            let at = rig.file(THEIRS);
            let Ok(meta) = std::fs::metadata(&at) else {
                return format!("{kind}:nothing");
            };
            let old = meta.len() as usize;
            let op = match dice.roll(2) {
                0 => erased(id),
                _ => noted(id),
            };
            let event = Event::new(DeviceId(THEIRS.into()), jiff::Timestamp::now(), op);
            let line = serde_json::to_string(&event).unwrap();
            if line.len() >= old {
                return format!("{kind}:too short");
            }
            let mut said = format!("{line:<width$}\n", width = old - 1);
            if kind == 10 {
                let next = Event::new(
                    DeviceId(THEIRS.into()),
                    jiff::Timestamp::now(),
                    noted(rig.other),
                );
                said.push_str(&serde_json::to_string(&next).unwrap());
                said.push('\n');
            }
            let date = meta.modified().unwrap();
            std::fs::write(&at, said).unwrap();
            set_date(&at, date + Duration::from_secs(5));
        }
    }
    format!("{kind}:{device}:{}", id == rig.shared)
}

fn copied(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for one in std::fs::read_dir(from).unwrap() {
        let one = one.unwrap();
        let target = to.join(one.file_name());
        match one.file_type().unwrap().is_dir() {
            true => copied(&one.path(), &target),
            false => {
                std::fs::copy(one.path(), target).unwrap();
            }
        }
    }
}

#[test]
fn a_checked_write_answers_as_one_that_reads_the_whole_history_after_any_steps() {
    let (mut short, mut refused, mut taken) = (0, 0, 0);
    let mut doubts = BTreeMap::new();

    for seed in 1..=200u64 {
        let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let rig = rig();
        rig.warmed();
        let mut near = rig.store();
        let steps: Vec<_> = (0..dice.roll(5)).map(|_| a_step(&rig, &mut dice)).collect();
        let copy = rig.tmp.path().join("copy");
        copied(&rig.root, &copy);
        let mut whole = open(&copy, MINE);
        let id = rig.shared;
        let mut answers = Vec::new();

        for turn in 0..2 {
            let said = format!("seed {seed}, turn {turn}, steps {steps:?}");
            let before_near = newest(&rig.root);
            let before_whole = newest(&copy);
            let judged = whole
                .append_batch_unless(vec![noted(id)], |events| {
                    crate::State::gone_from(events, id)
                })
                .unwrap();
            let written = near.append_batch_on(vec![noted(id)], id).unwrap();

            if let Some(written) = &written {
                assert!(written[0].timestamp > before_near, "{said}");
            }
            if let Some(judged) = &judged {
                assert!(judged[0].timestamp > before_whole, "{said}");
            }
            match near.doubted() {
                None => short += 1,
                Some(why) => *doubts.entry(why.code()).or_insert(0) += 1,
            }
            answers.push((written.is_some(), judged.is_some()));
        }

        for (turn, (written, judged)) in answers.iter().enumerate() {
            assert_eq!(written, judged, "seed {seed}, turn {turn}, steps {steps:?}");
            match written {
                true => taken += 1,
                false => refused += 1,
            }
        }
    }

    assert!(short > 40, "short {short}, doubts {doubts:?}");
    assert!(doubts.contains_key("rewritten"), "doubts {doubts:?}");
    assert!(taken > 20, "taken {taken}");
    assert!(refused > 20, "refused {refused}");
}

const CROWD_DIR: &str = "TISTY_KNOWN_CROWD_DIR";
const CROWD_WHO: &str = "TISTY_KNOWN_CROWD_WHO";
const CROWD_SHARED: usize = 24;
const ROUNDS: usize = 90;

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
struct Tally {
    wrote: Vec<Event>,
    refused: usize,
    short: usize,
    gone: usize,
    broke: Vec<String>,
}

impl Tally {
    fn turned(&mut self, why: Error) {
        match why {
            Error::AlreadyRunning => self.refused += 1,
            why => self.broke.push(format!("{why:?}")),
        }
    }
}

fn a_hand_in_the_crowd(dir: &Path, who: usize) -> Tally {
    let (root, cache) = (dir.join("store"), dir.join("cache"));
    let mut tally = Tally::default();
    let mut dice = Dice(0x5851_F42D_4C95_7F2D ^ (who as u64 + 1));
    let mut made = 0;
    let shared: Vec<Ulid> =
        serde_json::from_slice(&std::fs::read(dir.join("shared.json")).unwrap()).unwrap();

    for round in 0..ROUNDS {
        let state = match crate::cache::project(&root, &cache) {
            Ok(state) => state,
            Err(why) => {
                match why {
                    Error::TornTail { .. } => tally.refused += 1,
                    why => tally.turned(why),
                }
                continue;
            }
        };
        let mut store = open(&root, MINE);
        let held: Vec<Ulid> = shared
            .iter()
            .copied()
            .filter(|id| state.tasks.contains_key(id))
            .collect();
        let picked = (!held.is_empty()).then(|| held[dice.roll(held.len() as u64) as usize]);
        let outcome = match picked {
            Some(id) if round % 11 == 10 => store.append_batch_on(vec![erased(id)], id),
            Some(id) if round % 3 != 0 => store.append_batch_on(vec![noted(id)], id),
            _ => {
                made += 1;
                store
                    .append_batch_last(vec![added(Ulid::generate(), &format!("hand {who} {made}"))])
                    .map(Some)
            }
        };
        match outcome {
            Ok(Some(written)) => {
                tally.short += usize::from(store.doubted().is_none());
                tally.wrote.extend(written);
            }
            Ok(None) => tally.gone += 1,
            Err(why) => tally.turned(why),
        }
    }
    tally
}

fn waited_for(at: &Path) {
    let until = Instant::now() + Duration::from_secs(60);
    while !at.exists() {
        assert!(Instant::now() < until, "nobody left {}", at.display());
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn known_child_in_the_crowd() {
    let (Ok(dir), Ok(who)) = (std::env::var(CROWD_DIR), std::env::var(CROWD_WHO)) else {
        return;
    };
    let dir = PathBuf::from(dir);
    std::fs::write(dir.join(format!("ready_{who}")), "").unwrap();
    waited_for(&dir.join("go"));
    let tally = a_hand_in_the_crowd(&dir, who.parse().unwrap());
    std::fs::write(
        dir.join(format!("tally_{who}.json")),
        serde_json::to_vec(&tally).unwrap(),
    )
    .unwrap();
}

#[test]
fn four_processes_of_one_device_checking_and_writing_at_once_lose_and_revive_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("store");
    let shared: Vec<Ulid> = (0..CROWD_SHARED).map(|_| Ulid::generate()).collect();
    let seeded = open(&root, MINE)
        .append_batch(shared.iter().map(|id| added(*id, "shared chore")).collect())
        .unwrap();
    std::fs::write(
        tmp.path().join("shared.json"),
        serde_json::to_vec(&shared).unwrap(),
    )
    .unwrap();
    let mut children: Vec<_> = (1..=3)
        .map(|who| {
            child("known_child_in_the_crowd")
                .env(CROWD_DIR, tmp.path())
                .env(CROWD_WHO, who.to_string())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .unwrap()
        })
        .collect();
    for who in 1..=3 {
        waited_for(&tmp.path().join(format!("ready_{who}")));
    }
    std::fs::write(tmp.path().join("go"), "").unwrap();

    let mut tallies = vec![a_hand_in_the_crowd(tmp.path(), 0)];
    for child in &mut children {
        assert!(child.wait().unwrap().success(), "a child ran to the end");
    }
    for who in 1..=3 {
        let said = std::fs::read(tmp.path().join(format!("tally_{who}.json"))).unwrap();
        tallies.push(serde_json::from_slice(&said).unwrap());
    }

    let mut on_disk = Vec::new();
    for segment in segments_in(&root.join(MINE)).unwrap() {
        on_disk.extend(read_tail(&segment, 0).unwrap());
    }
    let key = |one: &Event| (one.timestamp, one.seq);
    let kept: BTreeSet<_> = on_disk.iter().map(key).collect();
    let told: Vec<&Event> = seeded
        .iter()
        .chain(tallies.iter().flat_map(|one| &one.wrote))
        .collect();
    let said: BTreeSet<_> = told.iter().map(|one| key(one)).collect();
    let summary: Vec<_> = tallies
        .iter()
        .map(|one| {
            (
                one.wrote.len(),
                one.short,
                one.gone,
                one.refused,
                &one.broke,
            )
        })
        .collect();

    assert!(
        tallies.iter().all(|one| one.broke.is_empty()),
        "{summary:?}"
    );
    assert_eq!(on_disk.len(), kept.len(), "a key was repeated: {summary:?}");
    assert_eq!(told.len(), said.len(), "two hands share a key: {summary:?}");
    assert_eq!(on_disk.len(), told.len(), "lost or unasked: {summary:?}");
    for one in &told {
        assert!(on_disk.contains(one), "written and lost: {one:?}");
    }
    on_disk.sort_by_key(key);
    let mut dead = BTreeSet::new();
    for one in &on_disk {
        let Some(id) = one.entity_id() else { continue };
        assert!(!dead.contains(&id), "written after its erasure: {one:?}");
        if matches!(one.op, Op::TaskDelete { .. }) {
            dead.insert(id);
        }
    }
    assert!(!dead.is_empty(), "no task was erased: {summary:?}");
    assert!(
        tallies.iter().map(|one| one.short).sum::<usize>() > 0,
        "no write took the short way: {summary:?}"
    );
    for one in &tallies {
        assert!(
            (one.wrote.len() + one.gone) * 2 >= ROUNDS,
            "a hand was turned away too often: {summary:?}"
        );
    }
}

fn long(rig: &Rig, device: &str) {
    for _ in 0..3 {
        open(&rig.root, device)
            .append(added(Ulid::generate(), &"sort the shelves ".repeat(20)))
            .unwrap();
    }
}

fn line_of(device: &str, at: jiff::Timestamp, op: Op) -> String {
    serde_json::to_string(&Event::new(DeviceId(device.into()), at, op)).unwrap()
}

fn overwritten(at: &Path, nth: usize, with: &str) {
    let whole = std::fs::read_to_string(at).unwrap();
    let mut lines: Vec<String> = whole.lines().map(str::to_owned).collect();
    let width = lines[nth].len();
    assert!(with.len() <= width);
    lines[nth] = format!("{with:<width$}");
    let changed = lines.join("\n") + "\n";
    assert_eq!(changed.len(), whole.len());
    let date = dated(at);
    std::fs::write(at, changed).unwrap();
    set_date(at, date + Duration::from_secs(5));
}

fn one_more(rig: &Rig, device: &str) {
    open(&rig.root, device)
        .append(added(Ulid::generate(), "one more"))
        .unwrap();
}

#[test]
fn an_erasure_written_over_an_early_line_of_a_file_that_then_grew_is_heard() {
    for device in [THEIRS, MINE] {
        let rig = rig();
        long(&rig, device);
        rig.warmed();
        let mut store = rig.store();
        let now = jiff::Timestamp::now();
        overwritten(
            &rig.file(device),
            1,
            &line_of(device, now, erased(rig.shared)),
        );
        one_more(&rig, device);

        let written = store
            .append_batch_on(vec![noted(rig.shared)], rig.shared)
            .unwrap();

        assert!(written.is_none(), "{device}");
        assert_eq!(store.doubted(), Some(Doubt::Rewritten), "{device}");
    }
}

#[test]
fn an_early_line_damaged_in_a_file_that_then_grew_stops_the_write() {
    let rig = rig();
    long(&rig, THEIRS);
    rig.warmed();
    let mut store = rig.store();
    overwritten(&rig.file(THEIRS), 1, "\0\0\0\0");
    one_more(&rig, THEIRS);

    assert!(store.append_batch_last(vec![noted(rig.shared)]).is_err());
}

#[test]
fn an_event_an_hour_ahead_written_over_an_early_line_of_a_file_that_then_grew_is_still_the_newest()
{
    let rig = rig();
    long(&rig, THEIRS);
    rig.warmed();
    let mut store = rig.store();
    let ahead = hours(1);
    overwritten(
        &rig.file(THEIRS),
        1,
        &line_of(THEIRS, ahead, noted(rig.other)),
    );
    let now = line_of(
        THEIRS,
        jiff::Timestamp::now(),
        added(Ulid::generate(), "one more"),
    );
    OpenOptions::new()
        .append(true)
        .open(rig.file(THEIRS))
        .unwrap()
        .write_all(format!("{now}\n").as_bytes())
        .unwrap();

    let written = store.append_batch_last(vec![noted(rig.shared)]).unwrap();

    assert!(written[0].timestamp > ahead);
}

#[test]
fn a_last_line_read_without_its_newline_is_read_again_once_more_follows() {
    let rig = rig();
    let line = line_of(
        THEIRS,
        jiff::Timestamp::now(),
        added(Ulid::generate(), "no newline"),
    );
    OpenOptions::new()
        .append(true)
        .open(rig.file(THEIRS))
        .unwrap()
        .write_all(line.as_bytes())
        .unwrap();
    let mut store = rig.store();
    store
        .append_batch_on(vec![noted(rig.shared)], rig.shared)
        .unwrap();
    open(&rig.root, THEIRS).append(erased(rig.shared)).unwrap();

    let written = store
        .append_batch_on(vec![noted(rig.shared)], rig.shared)
        .unwrap();

    assert!(written.is_none());
    assert_eq!(store.doubted(), Some(Doubt::Rewritten));
}
