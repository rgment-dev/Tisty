//! The options of a menu that wait for what a document says or for a folder the person gave, judged with no plugin asked.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use tisty_core::api::documents::selecting::{Selection, Sight};
use tisty_core::cache::Cache;
use tisty_core::event::DeviceId;
use tisty_core::model::{FolderId, Kept};
use tisty_core::{Paths, State};
use tisty_plugin::bars::When;
use tisty_plugin::contributes::{Bar, BarItem};
use tisty_plugin::record::Installed;

use super::selected::selection;
use crate::plugin_bridge::{Approved, doc_named, doc_reached};
use crate::plugin_cards::folder_of;
use crate::plugin_folders::Given;
use crate::plugin_items::readers;
use crate::{Session, held};

/// What a menu opens on: a document with the folder it is in, or a folder.
struct Under<'a> {
    kept: Option<&'a Kept>,
    folder: Option<FolderId>,
}

struct Ground<'a> {
    state: &'a State,
    paths: &'a Paths,
    computer: &'a DeviceId,
}

impl<'a> Ground<'a> {
    fn under(&self, at: Bar, id: &str) -> Option<Under<'a>> {
        match at {
            Bar::Doc => {
                let kept = doc_named(self.state, id)?;
                Some(Under {
                    kept: Some(kept),
                    folder: folder_of(self.state, kept),
                })
            }
            Bar::Folder => Some(Under {
                kept: None,
                folder: Some(id.parse().ok()?),
            }),
            _ => None,
        }
    }

    fn is_as_asked(&self, record: &Installed, when: &When, kept: Option<&Kept>) -> bool {
        let Some(asked) = &when.filter else {
            return true;
        };
        let read = serde_json::from_value(asked.clone()).ok();
        let read = read.and_then(|filter| selection(filter, &|_| None, "when").ok());
        let (Some(kept), Some(read)) = (kept, read) else {
            return false;
        };
        let only = Selection {
            docs: [kept.id].into(),
            ..read
        };
        let cache = Cache::open(self.paths.cache()).ok().flatten();
        let sight = Sight {
            state: self.state,
            root: &self.paths.docs(),
            cache: cache.as_ref(),
            computer: self.computer,
            reaches: &|one| doc_reached(self.state, record, one),
        };
        !only.over(&sight).picked.is_empty()
    }

    fn met(
        &self,
        records: &[Installed],
        (at, id): (Bar, &str),
        given: &Given<'_>,
        bars: impl Fn(&Installed) -> Vec<BarItem>,
    ) -> BTreeMap<String, Vec<String>> {
        let Some(under) = self.under(at, id) else {
            return BTreeMap::new();
        };
        let readers = readers(self.state, records, at, id);
        let over = under.folder.and_then(|folder| given.over(folder));
        let holds = |record: &Installed, when: &When| {
            let shown = over.is_some_and(|(_, plugin)| plugin == record.id);
            (when.folder.is_none() || shown) && self.is_as_asked(record, when, under.kept)
        };
        let reading = records.iter().filter(|one| readers.contains(&one.id));
        reading
            .map(|record| {
                let here = bars(record).into_iter().filter(|one| {
                    let when = one.when.as_ref().filter(|when| when.looks());
                    one.at == at && when.is_some_and(|when| holds(record, when))
                });
                (record.id.clone(), here.map(|one| one.id).collect())
            })
            .collect()
    }
}

/// The options that wait for a document or a folder such as this one, by plugin. One left out does not show.
#[tauri::command(async)]
pub fn plugin_bars_met(
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
    at: Bar,
    id: String,
    plugins: BTreeSet<String>,
) -> BTreeMap<String, Vec<String>> {
    let (state, paths, computer) = {
        let now = held(&session);
        let computer = now.config.device_id.clone();
        (Arc::clone(&now.state), now.paths.clone(), computer)
    };
    let cache = paths.plugins();
    let mut records = approved.records();
    records.retain(|one| plugins.contains(&one.id));
    let given = Given::read(&state, &paths.private(), &cache);
    let ground = Ground {
        state: &state,
        paths: &paths,
        computer: &computer,
    };
    ground.met(&records, (at, &id), &given, |record| {
        let manifest = crate::plugin_open::approved_manifest(&cache, record);
        manifest.map_or_else(Vec::new, |one| one.contributes.bars)
    })
}

#[cfg(test)]
#[path = "bars_test.rs"]
mod tests;
