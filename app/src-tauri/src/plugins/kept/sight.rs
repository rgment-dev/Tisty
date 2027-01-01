//! The tasks and documents one plugin gets to see, and what is told beside them.

use std::collections::HashSet;
use std::path::Path;

use tisty_core::State;
use tisty_core::api::documents::policy::{self, Index};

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
    /// One task or document of the person, and whether the plugin reaches it.
    pub(crate) fn meets(&mut self, id: String, reached: bool) {
        if reached {
            self.shown.insert(id.clone());
        }
        self.known.insert(id);
    }

    /// One it reaches by its id alone.
    pub(crate) fn meets_named(&mut self, id: &str) {
        self.shown.insert(id.to_owned());
    }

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
