use tisty_core::event::{DeviceId, TaskAdd, TaskPatch};
use tisty_core::model::{DateSpec, Priority, Tag, Task};
use tisty_core::{Op, Paths, State, Store};
use ulid::Ulid;

use super::landing_as_read;
use crate::mcp::kept::refused::Refused;

#[test]
fn what_another_sets_on_a_task_after_it_was_read_is_never_written_over() {
    let room = tempfile::tempdir().unwrap();
    let paths = Paths::new(room.path().join("data"), room.path().join("config"));
    let open = |id: &str| Store::open(paths.store(), DeviceId(id.into())).unwrap();
    let (mut first, mut second) = (open("dev_first"), open("dev_second"));
    let id = Ulid::generate();
    let made = Op::TaskAdd {
        id,
        d: TaskAdd::new("pay the rent", "a0"),
    };
    first.append_batch_tagged(vec![made], false, false).unwrap();
    let stands = |store: &Store| -> Task {
        State::replay(&store.read_all().unwrap())
            .tasks
            .remove(&id)
            .unwrap()
    };
    let rings = |at: &str| TaskPatch {
        reminders: Some(vec![DateSpec::floating(
            at.parse().unwrap(),
            "America/Santiago",
        )]),
        ..Default::default()
    };
    let tagged = |tag: &str| TaskPatch {
        tags: Some(vec![Tag::written(tag).unwrap()]),
        ..Default::default()
    };
    let ranked = |priority| TaskPatch {
        priority: Some(priority),
        ..Default::default()
    };

    for (theirs, ours) in [
        (rings("2030-01-01T09:00:00"), rings("2030-01-02T09:00:00")),
        (tagged("home"), tagged("bank")),
        (ranked(Priority::Do), ranked(Priority::Minor)),
    ] {
        let read = stands(&second);
        assert!(landing_as_read(&mut first, &read, theirs).is_ok());
        let kept = stands(&second);
        let Err(Refused::Tool(said)) = landing_as_read(&mut second, &read, ours.clone()) else {
            panic!("{ours:?} was worked out from what the task no longer holds");
        };
        assert!(said.contains("moved while you were writing"), "{said}");
        assert_eq!(stands(&second), kept);
        assert!(landing_as_read(&mut second, &kept, ours).is_ok());
    }
}
