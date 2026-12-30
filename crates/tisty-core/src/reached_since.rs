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
    let mut since = None;
    as_it_went(events, those, |event, state| {
        since = match reached(state) {
            None => since,
            Some(true) => since.or(Some(event.timestamp)),
            Some(false) => None,
        };
    });
    since
}

/// How all of `those` and the places they may be in stood after each thing that was written of them.
pub fn as_it_went(events: &[Event], those: &BTreeSet<Ulid>, mut each: impl FnMut(&Event, &State)) {
    let mut state = State::default();
    for event in events.iter().filter(|one| tells(one, those)) {
        state.apply(event);
        each(event, &state);
    }
}

/// The same of a few documents, without what is done to a place none of them is in or under.
pub fn as_they_went(events: &[Event], docs: &BTreeSet<Ulid>, mut each: impl FnMut(&Event, &State)) {
    let mut above = BTreeSet::new();
    as_it_went(events, docs, |event, state| {
        let about = event.op.about_whom();
        if event.op.about_a_place() && about.is_some_and(|id| !above.contains(&id)) {
            return;
        }
        above = places_above(state, docs);
        each(event, state);
    });
}

/// Every folder any of those is in, up to the top, and one named there that is not here yet.
fn places_above(state: &State, docs: &BTreeSet<Ulid>) -> BTreeSet<Ulid> {
    let mut all = BTreeSet::new();
    for doc in docs.iter().filter_map(|id| state.docs.get(id)) {
        let mut at = doc.folder;
        while let Some(one) = at.filter(|one| all.insert(*one)) {
            at = state.folders.get(&one).and_then(|one| one.parent);
        }
    }
    all
}

#[cfg(test)]
#[path = "reached_since_test.rs"]
mod tests;
