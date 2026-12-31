//! What a plugin gets to see of the tasks and documents, as a whole.

use std::collections::HashSet;
use std::path::Path;

use tisty_core::State;
use tisty_core::api::documents::policy::{self, Index};
use tisty_core::model::Kept;
use tisty_plugin::record::Installed;

use super::reach::{
    doc_judged, held_back, page_reached, put_away, tag_reached, task_reached, task_within,
};

// A node is shown when the plugin reaches its task or document; a tag or a file only beside one.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Sight {
    shown: HashSet<String>,
    known: HashSet<String>,
    without_tags: bool,
    without_files: bool,
}

// An index a step behind may still hold a task or document gone from the state: only a tag or a file passes unknown.
impl Sight {
    /// Whether it is a task or a document in sight, and never a tag or a file.
    #[cfg(tisty_flag = "plugin_api_next")]
    pub(crate) fn holds_node(&self, id: &str) -> bool {
        self.shown.contains(id)
    }

    pub(crate) fn unseen(&self) -> HashSet<String> {
        self.known.difference(&self.shown).cloned().collect()
    }

    #[cfg(tisty_flag = "plugin_api_next")]
    pub(crate) fn narrow_to(&mut self, shown: HashSet<String>, tags: bool, files: bool) {
        self.shown = shown;
        self.without_tags = !tags;
        self.without_files = !files;
    }

    pub(crate) fn shows(&self, id: &str) -> bool {
        self.shown.contains(id)
            || (!self.known.contains(id)
                && match id.starts_with('#') {
                    true => !self.without_tags,
                    false => id.contains('/') && !self.without_files,
                })
    }

    pub(crate) fn in_the_brain(mut self, docs: &Path, state: &State) -> Self {
        let kept_out = |class: &str| !policy::of(state, class).counts(Index::Brain);
        let mut classes = [policy::DOC, policy::IDEAS]
            .into_iter()
            .chain(policy::marked::chosen(state));
        if !classes.any(kept_out) {
            return self;
        }
        let judged = policy::Classes::read(docs, state);
        for kept in state.docs.values() {
            if self.shown.contains(&kept.file)
                && policy::class_unread(state, kept) != policy::DIARY
                && !judged.policy(state, kept).counts(Index::Brain)
            {
                self.shown.remove(&kept.file);
            }
        }
        self
    }
}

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
        if shown {
            seen.shown.insert(id.clone());
        }
        seen.known.insert(id);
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
        seen.shown.insert(id.to_owned());
    }
    seen.shows(id).then_some(seen)
}
