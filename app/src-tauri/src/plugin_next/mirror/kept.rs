//! Whether what a plugin keeps in step goes on or stands still on this computer, with nothing outside Tisty looked at.

use std::collections::BTreeSet;
use std::path::Path;

use tisty_core::State;
use tisty_core::api::documents::selecting::{Headers, Selected, Selection, Sight};
use tisty_core::api::syncing::mirror::{Book, Union, Ways};
use tisty_core::cache::Cache;
use tisty_core::event::DeviceId;
use tisty_core::model::{DocId, Kept};
use tisty_plugin::bars::OfMirrors;
use tisty_plugin::record::Installed;

use super::list::Looked;
use super::needs;
use crate::plugins::door::mirrors::StandsNow;
use crate::plugins::kept::mirrors::Mirrored;
use crate::plugins::kept::synced::whose;

pub struct Here<'a> {
    pub state: &'a State,
    pub root: &'a Path,
    pub cache: Option<&'a Cache>,
    pub computer: &'a DeviceId,
    pub book: &'a Book,
    /// Whether the person still gives the plugin that place, for those ways.
    pub gives: &'a dyn Fn(&str, Ways) -> bool,
}

impl Here<'_> {
    /// How all of those documents stand in the mirrors of the plugin, or nothing when none of them is in one.
    pub fn stand(&self, record: &Installed, those: &dyn Fn(&Kept) -> bool) -> Option<OfMirrors> {
        let by = whose(record);
        let mut stands = None;
        let mut read = Headers::default();
        for set in self.state.mirrors().filter(|set| *set.whose == by) {
            let mirror = set.name();
            let agreed = self.book.granted(&mirror, &set.print()).is_some();
            let Some(union) = set.union.as_ref().filter(|_| agreed) else {
                continue;
            };
            let may = |kept: &Kept, permission| {
                StandsNow::of(record).reaches(self.state, kept, permission)
            };
            let sight = Sight {
                state: self.state,
                root: self.root,
                cache: self.cache,
                computer: self.computer,
                plugin: &record.id,
                // The document its pages are asked by is not one of them, and without it there would be none.
                reaches: &|kept| {
                    let asked = those(kept) && !self.state.held_away(kept);
                    (asked || union.of.parent == Some(kept.id))
                        && needs(union.ways).all(|one| may(kept, one))
                },
            };
            let docs: BTreeSet<_> = within(union.of.over_read(&sight, &mut read))
                .map(|kept| kept.id)
                .collect();
            let given = (union.to.iter()).filter(|to| (self.gives)(&to.place, union.ways));
            for to in given {
                let asked = Selection {
                    docs: docs.clone(),
                    fields: to.when.clone(),
                    ..Selection::default()
                };
                // One that names no document would take in every one.
                if asked.docs.is_empty() {
                    break;
                }
                for kept in within(asked.over_read(&sight, &mut read)) {
                    let doc = kept.id.to_string();
                    if !self.book.paused(&mirror, &doc, &to.place) {
                        return Some(OfMirrors::Kept);
                    }
                    stands = Some(OfMirrors::Paused);
                }
            }
        }
        stands
    }
}

/// Which of those a union takes by what it says alone, with no look at a yes nor at its folders.
pub fn takes(
    looked: &Looked,
    plugin: &dyn Mirrored,
    union: &Union,
    those: &BTreeSet<DocId>,
) -> BTreeSet<DocId> {
    // Only its files say what came in by it, and nobody reads them here.
    if union.only_comes() {
        return those.clone();
    }
    if !union.picks() {
        return BTreeSet::new();
    }
    let sight = Sight {
        state: &looked.state,
        root: &looked.paths.docs(),
        cache: None,
        computer: &looked.here,
        plugin: plugin.id(),
        reaches: &|kept| those.contains(&kept.id) || union.of.parent == Some(kept.id),
    };
    let taken = within(union.of.over(&sight)).map(|kept| kept.id);
    taken.filter(|id| those.contains(id)).collect()
}

// One nobody can tell yet did not leave its mirror: it waits there, and the person may still pause it.
fn within(selected: Selected<'_>) -> impl Iterator<Item = &Kept> {
    let picked = selected.picked.into_iter().map(|one| one.kept);
    picked.chain(selected.unread).chain(selected.strange)
}

#[cfg(test)]
#[path = "kept_test.rs"]
mod tests;
