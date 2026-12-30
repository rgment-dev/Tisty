use std::collections::BTreeSet;

use ulid::Ulid;

use crate::event::Event;
use crate::state::State;

// What is of none of them and of no place they may be in says nothing of where they stood.
fn tells(event: &Event, those: &BTreeSet<Ulid>) -> bool {
    let about = event.op.about_whom();
    event.op.about_a_place() || about.is_none_or(|id| those.contains(&id))
}

/// Since when `reached` holds without a break, as each thing stood at the time, its birth at the earliest. `those` are what it looks at, folders and lists aside;
/// it answers `None` while there is nothing to look at, which breaks nothing.
pub fn reached_since(
    events: &[Event],
    those: &BTreeSet<Ulid>,
    reached: impl Fn(&State) -> Option<bool>,
) -> Option<jiff::Timestamp> {
    let mut state = State::default();
    let mut since = None;
    for event in events.iter().filter(|one| tells(one, those)) {
        state.apply(event);
        since = match reached(&state) {
            None => since,
            Some(true) => since.or(Some(event.timestamp)),
            Some(false) => None,
        };
    }
    since
}

#[cfg(test)]
#[path = "reached_since_test.rs"]
mod tests;
