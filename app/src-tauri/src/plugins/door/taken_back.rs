use std::path::Path;

use tisty_core::State;
use tisty_core::api::syncing::agents;
use tisty_plugin::bridge::holds;
use tisty_plugin::manifest::Reach;
use tisty_plugin::record::{Grant, Installed};

use crate::plugins::kept::found::folders_up;

const DOCS: &str = "docs.read";

/// Those judged together with reading: while the plugin reads, they reach no further than it does.
const BOUND: [&str; 6] = [
    "history.keep",
    "history.read",
    "history.restore",
    "mirror.in",
    "mirror.out",
    "reviews.propose",
];

#[derive(Debug, PartialEq, Eq)]
enum Left {
    AsItIs,
    HeldTo(String),
    Nothing,
}

/// What is left of a permission held to the folder `mine`, or to none, without the reading that held it to `reads`.
fn left(mine: Option<&str>, reads: &[String], inside: &dyn Fn(&str, &str) -> bool) -> Left {
    let held_to = |place: Option<&String>| place.cloned().map_or(Left::Nothing, Left::HeldTo);
    match mine {
        None => held_to(reads.first()),
        Some(mine) if reads.iter().any(|read| inside(mine, read)) => Left::AsItIs,
        Some(mine) => held_to(reads.iter().find(|read| inside(read, mine))),
    }
}

fn place_of(state: &State, grant: &Grant) -> Option<String> {
    match (&grant.within, &grant.reach) {
        (_, Reach::Root(root)) => {
            Some(agents::root_of(state).map_or_else(|| root.name().to_owned(), |id| id.to_string()))
        }
        (Some(within), _) => Some(within.clone()),
        (None, Reach::Folder(folder)) => Some(folder.clone()),
        _ => None,
    }
}

/// The record without what taking the reading back would widen. What the person has just chosen is left as they chose it.
pub fn widening_nothing(
    state: &State,
    before: &Installed,
    mut after: Installed,
    chosen: &[Grant],
) -> Installed {
    if !holds(before, DOCS) || holds(&after, DOCS) {
        return after;
    }
    let read = before.granted.iter().filter(|one| one.id == DOCS);
    let read = read.filter(|one| before.within_ceiling(one));
    let Some(reads) = read
        .map(|one| place_of(state, one))
        .collect::<Option<Vec<_>>>()
    else {
        return after;
    };
    let inside = |one: &str, of: &str| {
        one == of || folders_up(state, one.parse().ok()).contains(&of.to_owned())
    };
    after.granted.retain_mut(|one| {
        if !BOUND.contains(&one.id.as_str()) || chosen.iter().any(|new| new.same_reach(one)) {
            return true;
        }
        match left(place_of(state, one).as_deref(), &reads, &inside) {
            Left::AsItIs => true,
            // One over a folder of Tisty's own cannot be held to less of it.
            Left::HeldTo(_) if matches!(one.reach, Reach::Root(_)) => false,
            Left::HeldTo(place) => {
                one.within = Some(place);
                true
            }
            Left::Nothing => false,
        }
    });
    after
}

/// The same for what changed with no person asking, as a version Tisty brings.
pub fn settled(state: &State, before: &[Installed], cache: &Path) {
    for now in tisty_plugin::approved::installed(cache) {
        let Some(was) = before.iter().find(|was| was.id == now.id) else {
            continue;
        };
        let held = widening_nothing(state, was, now.clone(), &[]);
        if held != now {
            let _ = crate::answers::plugins::recorded(cache, held);
        }
    }
}

#[cfg(test)]
#[path = "taken_back_test.rs"]
mod tests;
