//! The trees of each plugin as the window draws them.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tisty_core::State;
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::trees::TreeRow;
use tisty_plugin::keeping::Chosen;
use tisty_plugin::record::Installed;
use tisty_plugin::stands::Stands;
use tisty_plugin::trees::PERMISSION;

use crate::plugin_bridge::cards;
use crate::plugin_sheets::Sheets;
use crate::plugins::door::reach::doc_reached;
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::folders::Given;
#[cfg(tisty_flag = "plugin_api_next")]
use crate::plugins::kept::trees::asked;
use crate::plugins::kept::trees::{Ground, Said, Shelf, Shown, Sight, Spot, only};
use crate::{Session, held};

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Standing {
    pub plugin: String,
    pub tree: String,
    pub root: Stands,
    /// The folder of the person's they are of, or none for the one of the agents.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    pub rows: Vec<TreeRow>,
    /// The documents that say something else than when the plugin told how they stood.
    pub unsure: Vec<String>,
    /// Whether some of its rows ask for documents.
    #[cfg(tisty_flag = "plugin_api_next")]
    pub asks: bool,
    /// The documents its rows ask for that are after them, and why.
    #[cfg(tisty_flag = "plugin_api_next")]
    pub apart: BTreeMap<String, asked::Apart>,
}

fn told(sight: &Sight<'_>, ground: Ground<'_>, tree: String, shown: Shown) -> Standing {
    #[cfg(tisty_flag = "plugin_api_next")]
    let said = shown.asked.unwrap_or(shown.rows);
    #[cfg(not(tisty_flag = "plugin_api_next"))]
    let said = shown.rows;
    let rows = sight.within(said);
    let now = sight.marks(&rows);
    #[cfg(tisty_flag = "plugin_api_next")]
    let (asks, asked::Answered { rows, apart }) =
        (asked::any(&rows), asked::answered(sight, ground, rows));
    #[cfg(not(tisty_flag = "plugin_api_next"))]
    let _ = ground;
    let unsure = now
        .into_iter()
        .filter(|(id, now)| shown.marks.get(id) != Some(now))
        .map(|(id, _)| id)
        .collect();
    Standing {
        plugin: sight.plugin.to_owned(),
        tree,
        root: sight.spot.root(),
        folder: sight.spot.folder().map(|id| id.to_string()),
        rows,
        unsure,
        #[cfg(tisty_flag = "plugin_api_next")]
        asks,
        #[cfg(tisty_flag = "plugin_api_next")]
        apart,
    }
}

/// What a plugin no longer open, or open with another package, left behind is gone from the disk too.
pub fn forget_all_but<'a>(private: &Path, open: impl Iterator<Item = &'a Installed>) {
    let kept: BTreeMap<&str, &str> = open
        .filter(|record| holds(record, PERMISSION))
        .map(|record| (record.id.as_str(), record.print.as_str()))
        .collect();
    only(private, |id, said| {
        kept.get(id) == Some(&said.print.as_str())
    });
}

/// The rows of whoever shows the folder, or none where nobody does.
pub(crate) fn standing(
    private: &Path,
    approved: &Approved,
    keeper: &str,
    (state, ground): (&State, Ground<'_>),
) -> Vec<Standing> {
    let Some((record, said)) = said_by(&mut Shelf::read(private), approved, keeper) else {
        return Vec::new();
    };
    let sight = Sight {
        state,
        plugin: &record.id,
        spot: Spot::Agents,
        docs: &|kept| doc_reached(state, &record, kept),
        folders: &|id| cards::folder_reached(state, &record, id),
    };
    said.trees
        .into_iter()
        .map(|(tree, shown)| told(&sight, ground, tree, shown))
        .collect()
}

/// The rows of each folder the person gave to a plugin that is open and may put them.
pub(crate) fn standing_in(
    private: &Path,
    approved: &Approved,
    given: &Given<'_>,
    (state, ground): (&State, Ground<'_>),
) -> Vec<Standing> {
    let mut shelf = Shelf::read(private);
    let mut said = BTreeMap::new();
    let mut all = Vec::new();
    for (folder, plugin) in given.all() {
        let whose = said
            .entry(plugin)
            .or_insert_with(|| said_by(&mut shelf, approved, plugin));
        let Some((record, said)) = whose else {
            continue;
        };
        if !cards::folder_reached(state, record, folder) {
            continue;
        }
        let sight = Sight {
            state,
            plugin: &record.id,
            spot: Spot::Given(folder, given),
            docs: &|kept| doc_reached(state, record, kept),
            folders: &|id| cards::folder_reached(state, record, id),
        };
        let trees = said.folders.remove(&folder).unwrap_or_default();
        all.extend(
            trees
                .into_iter()
                .map(|(tree, shown)| told(&sight, ground, tree, shown)),
        );
    }
    all
}

/// What a plugin said last, while it is open with the same package and may put rows.
fn said_by(shelf: &mut Shelf, approved: &Approved, id: &str) -> Option<(Installed, Said)> {
    let record = approved.record(id)?;
    let said = shelf.0.remove(id)?;
    (record.print == said.print && holds(&record, PERMISSION)).then_some((record, said))
}

#[tauri::command(async)]
pub fn plugin_trees(
    session: tauri::State<'_, Mutex<Session>>,
    sheets: tauri::State<'_, Sheets>,
    approved: tauri::State<'_, Approved>,
) -> Vec<Standing> {
    let (state, paths, computer) = {
        let now = held(&session);
        let computer = now.store.device().clone();
        (Arc::clone(&now.state), now.paths.clone(), computer)
    };
    let ground = (&paths, &computer);
    let private = paths.private();
    let given = Given::read(&state, &private, &paths.plugins());
    let mut all = match sheets.keeper(&approved, &Chosen::read(&private)) {
        Some(keeper) => standing(&private, &approved, &keeper, (&state, ground)),
        None => Vec::new(),
    };
    all.extend(standing_in(&private, &approved, &given, (&state, ground)));
    all
}
