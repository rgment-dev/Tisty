//! What a plugin gets to see of the tasks and documents, as a whole.

use std::path::Path;

use tisty_core::State;
use tisty_core::model::Kept;
use tisty_plugin::record::Installed;

use super::reach::{
    doc_judged, held_back, page_reached, put_away, tag_reached, task_reached, task_within,
};
use crate::plugins::kept::sight::Sight;

pub(crate) fn sight(state: &State, record: &Installed) -> Sight {
    sight_telling(state, record, &|kept| put_away(state, kept))
}

pub(crate) fn sight_telling(
    state: &State,
    record: &Installed,
    away: &dyn Fn(&Kept) -> bool,
) -> Sight {
    let tasks = state
        .tasks
        .values()
        .map(|task| (task.id.to_string(), task_reached(record, task)));
    let docs = state.docs.values().map(|kept| {
        let shown = state.doc_in_sight(kept)
            && match state.of_a_task(kept) {
                Some(task) => page_reached(state, record, kept, task),
                None => {
                    let held_back = held_back(record, || away(kept));
                    doc_judged(state, record, kept, "docs.read", held_back)
                }
            };
        (kept.file.clone(), shown)
    });
    let mut seen = Sight::default();
    for (id, shown) in tasks.chain(docs) {
        seen.meets(id, shown);
    }
    seen
}

/// The same for one it asks for by its id, or nothing when that one is not in sight.
pub(crate) fn sight_of(state: &State, docs: &Path, record: &Installed, id: &str) -> Option<Sight> {
    if let Some(tag) = id.strip_prefix('#')
        && !tag_reached(state, record, tag)
    {
        return None;
    }
    let mut seen = sight(state, record).in_the_brain(docs, state);
    let asked = id.parse().ok().and_then(|id| state.tasks.get(&id));
    if asked.is_some_and(|task| task_within(record, task)) {
        seen.meets_named(id);
    }
    seen.shows(id).then_some(seen)
}
