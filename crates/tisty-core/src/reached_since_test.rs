use super::*;
use crate::event::{DeviceId, DocAdd, Filed, FolderAdd, Op};
use crate::model::{DocId, FolderId};

fn event(second: i64, op: Op) -> Event {
    let at = at(second);
    Event::new(DeviceId("dev_a".to_owned()), at, op)
}

fn at(second: i64) -> jiff::Timestamp {
    jiff::Timestamp::from_second(second).unwrap()
}

fn id() -> ulid::Ulid {
    ulid::Ulid::generate()
}

fn folder(second: i64, id: FolderId, parent: Option<FolderId>) -> Event {
    let d = FolderAdd {
        name: "Notes".to_owned(),
        order: "a".to_owned(),
        parent,
        icon: None,
        color: None,
        computer: None,
    };
    event(second, Op::FolderAdd { id, d })
}

fn doc(second: i64, id: DocId, folder: Option<FolderId>) -> Event {
    let d = DocAdd {
        file: format!("dev_a-{id}"),
        order: "a".to_owned(),
        folder,
        ..DocAdd::default()
    };
    event(second, Op::DocAdd { id, d })
}

fn filed(folder: FolderId) -> Filed {
    Filed {
        folder: Some(Some(folder)),
        ..Filed::default()
    }
}

fn since(events: &[Event], doc: DocId, open: FolderId) -> Option<jiff::Timestamp> {
    reached_since(events, &[doc].into(), |state| {
        let mut up = state.docs.get(&doc)?.folder;
        while let Some(id) = up {
            if id == open {
                return Some(true);
            }
            up = state.folders.get(&id).and_then(|one| one.parent);
        }
        Some(false)
    })
}

#[test]
fn what_was_always_within_reach_is_told_since_it_was_born() {
    let (open, one) = (id(), id());
    let events = [folder(1, open, None), doc(2, one, Some(open))];
    assert_eq!(since(&events, one, open), Some(at(2)));
}

#[test]
fn what_came_from_elsewhere_is_told_from_when_it_came_the_last_time() {
    let (open, shut, one) = (id(), id(), id());
    let moved = |second, to| {
        event(
            second,
            Op::DocMove {
                id: one,
                d: filed(to),
            },
        )
    };
    let mut events = vec![
        folder(1, open, None),
        folder(1, shut, None),
        doc(2, one, Some(open)),
        moved(3, shut),
    ];
    assert_eq!(since(&events, one, open), None);
    events.push(moved(5, open));
    events.push(moved(7, open));
    assert_eq!(since(&events, one, open), Some(at(5)));
}

#[test]
fn a_folder_brought_within_reach_counts_for_what_is_in_it() {
    let (open, shut, one) = (id(), id(), id());
    let events = [
        folder(1, open, None),
        folder(1, shut, None),
        doc(2, one, Some(shut)),
        event(
            9,
            Op::FolderMove {
                id: shut,
                d: filed(open),
            },
        ),
    ];
    assert_eq!(since(&events, one, open), Some(at(9)));
}

#[test]
fn what_the_log_never_names_is_never_told() {
    assert_eq!(since(&[], id(), id()), None);
}
