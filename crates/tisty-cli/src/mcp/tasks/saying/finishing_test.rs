use tisty_core::event::{DeviceId, TaskAdd};
use tisty_core::{Op, Paths, State, Store};
use ulid::Ulid;

use super::{may_still_be_said, parts_open};
use crate::mcp::kept::refused::Refused;

#[test]
fn a_part_added_while_its_whole_was_being_said_done_keeps_it_open() {
    let room = tempfile::tempdir().unwrap();
    let paths = Paths::new(room.path().join("data"), room.path().join("config"));
    let mut store = Store::open(paths.store(), DeviceId("dev_agent".into())).unwrap();
    let whole = Ulid::generate();
    let mut add = |id, d| {
        let made = vec![Op::TaskAdd { id, d }];
        store.append_batch_tagged(made, false, false).unwrap();
        State::replay(&store.read_all().unwrap())
    };

    let read = add(whole, TaskAdd::new("move house", "a0"));
    let attended = read.agents_own(&read.tasks[&whole]);
    assert!(may_still_be_said(&read, whole, attended, false));
    assert!(parts_open(&read, &read.tasks[&whole]).is_none());

    let part = TaskAdd {
        part_of: Some(whole),
        ..TaskAdd::new("hire the van", "a1")
    };
    let held = add(Ulid::generate(), part);
    assert!(!may_still_be_said(&held, whole, attended, false));
    assert!(may_still_be_said(&held, whole, attended, true));
    let Some(Refused::Tool(said)) = parts_open(&held, &held.tasks[&whole]) else {
        panic!("the refusal has to name the part that came in");
    };
    assert!(said.contains("still has 1 part(s) open"), "{said}");
}
