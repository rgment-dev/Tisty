use tisty_core::api::syncing::agents::{self, Found, Kind};
use tisty_core::model::FolderId;

use super::agents_ledger;
use super::agents_sync::{gathered, memory_waiting_with, root_of, takeable_with};
use crate::session::Reads;
use crate::wiring::agents::{self as places, Homes};

pub(crate) fn takeable(session: &impl Reads, homes: &Homes, here: &str) -> Option<Vec<String>> {
    if !agents_ledger::open(session.paths(), here).consented() {
        return None;
    }
    let found = rules_and_skills(homes);
    Some(takeable_with(
        &gathered(session, here),
        homes,
        &found,
        &super::tisty_skills::bundled_here(),
    ))
}

fn rules_and_skills(homes: &Homes) -> Vec<Found> {
    let spots: Vec<agents::Place> = places::spots_here(homes)
        .into_iter()
        .filter(|one| one.kind != Kind::Memory)
        .collect();
    agents::found(&spots)
}

pub(crate) fn memory_waiting(session: &impl Reads, homes: &Homes, here: &str) -> Vec<FolderId> {
    let state = session.state();
    let Some(root) = root_of(state) else {
        return Vec::new();
    };
    if !agents_ledger::open(session.paths(), here).consented() {
        return Vec::new();
    }
    let (own, made) = agents::computer_folder(state, root, session.device());
    if made.is_some() {
        return Vec::new();
    }
    let spots: Vec<agents::Place> = places::spots_here(homes)
        .into_iter()
        .filter(|one| one.kind == Kind::Memory)
        .collect();
    let waiting = memory_waiting_with(&gathered(session, here), homes, &agents::found(&spots));
    state
        .folders
        .values()
        .filter(|one| one.parent == Some(own))
        .filter(|one| {
            waiting
                .iter()
                .any(|id| places::room_of(id) == Some(one.name.as_str()))
        })
        .map(|one| one.id)
        .collect()
}

#[cfg(test)]
#[path = "agents_takeable_test.rs"]
mod tests;
