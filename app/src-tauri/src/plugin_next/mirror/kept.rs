//! Whether what a plugin keeps in step goes on or stands still on this computer, with nothing outside Tisty looked at.

use std::path::Path;

use tisty_core::State;
use tisty_core::api::documents::selecting::{Selection, Sight};
use tisty_core::api::syncing::mirror::Book;
use tisty_core::cache::Cache;
use tisty_core::event::DeviceId;
use tisty_core::model::Kept;
use tisty_plugin::bars::OfMirrors;
use tisty_plugin::record::Installed;

use super::{needs, reached};
use crate::plugin_synced::whose;

pub struct Here<'a> {
    pub state: &'a State,
    pub root: &'a Path,
    pub cache: Option<&'a Cache>,
    pub computer: &'a DeviceId,
    pub book: &'a Book,
}

impl Here<'_> {
    /// How all of those documents stand in the mirrors of the plugin, or nothing when none of them is in one.
    pub fn stand(&self, record: &Installed, those: &dyn Fn(&Kept) -> bool) -> Option<OfMirrors> {
        let by = whose(record);
        let mut stands = None;
        for set in self.state.mirrors().filter(|set| *set.whose == by) {
            let mirror = set.name();
            let agreed = self.book.granted(&mirror, &set.print()).is_some();
            let Some(union) = set.union.as_ref().filter(|_| agreed) else {
                continue;
            };
            let may = |kept: &Kept, permission| reached(self.state, record, kept, permission);
            let sight = Sight {
                state: self.state,
                root: self.root,
                cache: self.cache,
                computer: self.computer,
                reaches: &|kept| {
                    those(kept)
                        && !self.state.held_away(kept)
                        && needs(union.ways).all(|one| may(kept, one))
                },
            };
            let docs: Vec<_> = union.of.over(&sight).picked;
            for to in &union.to {
                let asked = Selection {
                    docs: docs.iter().map(|one| one.kept.id).collect(),
                    fields: to.when.clone(),
                    ..Selection::default()
                };
                // One that names no document would take in every one.
                if asked.docs.is_empty() {
                    break;
                }
                for one in asked.over(&sight).picked {
                    let doc = one.kept.id.to_string();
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

#[cfg(test)]
#[path = "kept_test.rs"]
mod tests;
