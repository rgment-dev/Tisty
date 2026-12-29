use super::*;
use crate::event::{DeviceId, Event, Op, Refer, TaskAdd};
use crate::model::TaskId;
use crate::state::State;

fn event(seconds: i64, op: Op) -> Event {
    Event::new(
        DeviceId("dev_me".into()),
        jiff::Timestamp::from_second(crate::door::AGENTS_WIDER_FROM.as_second() + seconds).unwrap(),
        op,
    )
}

#[test]
fn every_kind_is_read_back_from_its_own_name() {
    for kind in RefKind::ALL {
        assert_eq!(RefKind::read(kind.name()), kind);
        assert_eq!(
            serde_json::to_value(kind).unwrap(),
            serde_json::Value::String(kind.name().into())
        );
    }
}

#[test]
fn a_kind_from_a_later_version_reads_as_other_and_stays_as_written() {
    let id = TaskId::from_parts(1, 1);
    let reference = RefId::from_parts(2, 2);
    let mut state = State::replay(&[
        event(
            0,
            Op::TaskAdd {
                id,
                d: TaskAdd::new("ship it", "a0"),
            },
        ),
        event(
            1,
            Op::TaskRef {
                id,
                d: Refer {
                    new: true,
                    kind: Some("hologram".into()),
                    title: Some(Some("a later thing".into())),
                    ..Refer::to(reference)
                },
            },
        ),
    ]);
    let held = &state.tasks[&id].referred[0];
    assert_eq!(held.kind, "hologram");
    assert_eq!(held.kind(), RefKind::Other);

    for off in [
        Op::TaskRef {
            id,
            d: Refer {
                kind: Some("web".into()),
                ..Refer::to(reference)
            },
        },
        Op::TaskRef {
            id,
            d: Refer::off(reference),
        },
    ] {
        let taken = event(2, off);
        let back = crate::undo::inverse(&taken, &state).unwrap();
        state.apply(&taken);
        for op in back {
            state.apply(&event(3, op));
        }
        assert_eq!(state.tasks[&id].referred[0].kind, "hologram");
    }
}
