use std::collections::{BTreeMap, VecDeque};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tisty_core::api::syncing::agents;
use tisty_core::model::{FolderId, Kept};
use tisty_core::paths::Paths;
use tisty_core::{DeviceId, State};
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_plugin::bridge::Method;
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::trees::{MOST_IN_A_SECOND, TreeRow, TreeShow, fits};
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::keeping::Chosen;
use tisty_plugin::record::Installed;
use tisty_plugin::stands::Stands;
use tisty_plugin::trees::PERMISSION;

use crate::plugin_bridge::cards;
use crate::plugin_sheets::Sheets;
use crate::plugins::door::reach::doc_reached;
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::folders::Given;
use crate::plugins::kept::found::doc_named;
use crate::to_window::ToWindow;
use crate::{Session, held};

#[cfg(tisty_flag = "plugin_api_next")]
mod asked;

const FILE: &str = "addon-trees.json";
const FOLDER: &str = "folder";
#[cfg(tisty_flag = "plugin_api_next")]
const ROWS: &str = "rows";
const A_SECOND: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Shown {
    root: Stands,
    rows: Vec<TreeRow>,
    /// What each document said when the plugin told how it stood.
    marks: BTreeMap<String, String>,
    /// The rows with those that ask for documents, when some do. Apart, so a Tisty that knows nothing of them still
    /// reads the rest.
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    asked: Option<Vec<TreeRow>>,
}

/// What the rows that ask for documents are looked for on: where the documents are, and which computer this is.
type Ground<'a> = (&'a Paths, &'a DeviceId);

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Said {
    print: String,
    trees: BTreeMap<String, Shown>,
    /// Those of each folder the person gave it. Apart, so a Tisty that knows nothing of them still reads the rest.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    folders: BTreeMap<FolderId, BTreeMap<String, Shown>>,
}

impl Said {
    fn of(&mut self, folder: Option<FolderId>) -> &mut BTreeMap<String, Shown> {
        match folder {
            Some(id) => self.folders.entry(id).or_default(),
            None => &mut self.trees,
        }
    }
}

/// The last tree each plugin said, kept on this computer alone and drawn before the plugin says another.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
struct Shelf(BTreeMap<String, Said>);

impl Shelf {
    fn read(private: &Path) -> Self {
        std::fs::read(private.join(FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    fn write(&self, private: &Path) -> tisty_core::Result<()> {
        std::fs::create_dir_all(private)?;
        let bytes = serde_json::to_vec(self)?;
        tisty_core::store::write_atomic(&private.join(FILE), &bytes)
    }
}

#[derive(Default)]
pub struct Trees {
    begun: Mutex<BTreeMap<String, VecDeque<Instant>>>,
}

static WRITING: Mutex<()> = Mutex::new(());

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Standing {
    plugin: String,
    tree: String,
    root: Stands,
    /// The folder of the person's they are of, or none for the one of the agents.
    #[serde(skip_serializing_if = "Option::is_none")]
    folder: Option<String>,
    rows: Vec<TreeRow>,
    /// The documents that say something else than when the plugin told how they stood.
    unsure: Vec<String>,
    /// Whether some of its rows ask for documents.
    #[cfg(tisty_flag = "plugin_api_next")]
    asks: bool,
    /// The documents its rows ask for that are after them, and why.
    #[cfg(tisty_flag = "plugin_api_next")]
    apart: BTreeMap<String, asked::Apart>,
}

fn mark(kept: &Kept) -> String {
    let wrote = kept.wrote.map(|at| at.to_string());
    kept.print.clone().or(wrote).unwrap_or_default()
}

/// The folder the rows are of.
#[derive(Clone, Copy)]
enum Spot<'a> {
    Agents,
    Given(FolderId, &'a Given<'a>),
}

impl Spot<'_> {
    fn root(self) -> Stands {
        match self {
            Self::Agents => Stands::Agents,
            Self::Given(..) => Stands::Chosen,
        }
    }

    fn folder(self) -> Option<FolderId> {
        match self {
            Self::Agents => None,
            Self::Given(folder, _) => Some(folder),
        }
    }

    fn holds(self, state: &State, kept: &Kept) -> bool {
        match self {
            Self::Agents => agents::holds(state, kept),
            Self::Given(folder, given) => given.goes_with(kept.folder, folder),
        }
    }

    fn holds_folder(self, state: &State, id: FolderId) -> bool {
        match self {
            Self::Agents => agents::holds_folder(state, id),
            Self::Given(folder, given) => id != folder && given.goes_with(Some(id), folder),
        }
    }
}

struct Sight<'a> {
    state: &'a State,
    record: &'a Installed,
    spot: Spot<'a>,
}

impl Sight<'_> {
    fn doc(&self, id: &str) -> Option<&Kept> {
        doc_named(self.state, id).filter(|kept| self.sees(kept))
    }

    fn sees(&self, kept: &Kept) -> bool {
        kept.page_of.is_none()
            && !self.state.held_away(kept)
            && self.spot.holds(self.state, kept)
            && doc_reached(self.state, self.record, kept)
    }

    fn folder(&self, id: &str) -> bool {
        let Some(folder) = id.parse().ok().and_then(|id| self.state.folders.get(&id)) else {
            return false;
        };
        folder.parent.is_some()
            && self.spot.holds_folder(self.state, folder.id)
            && cards::folder_reached(self.state, self.record, folder.id)
    }

    fn within(&self, rows: Vec<TreeRow>) -> Vec<TreeRow> {
        rows.into_iter()
            .filter(|row| match row {
                TreeRow::Doc { id, .. } => self.doc(id).is_some(),
                TreeRow::Folder { id, .. } => self.folder(id),
                _ => true,
            })
            .map(|row| row.holding(|rows| self.within(rows)))
            .collect()
    }

    fn marks(&self, rows: &[TreeRow]) -> BTreeMap<String, String> {
        stated(rows)
            .into_iter()
            .filter_map(|id| Some((id.to_owned(), mark(self.doc(id)?))))
            .collect()
    }

    fn standing(&self, ground: Ground<'_>, tree: String, shown: Shown) -> Standing {
        #[cfg(tisty_flag = "plugin_api_next")]
        let said = shown.asked.unwrap_or(shown.rows);
        #[cfg(not(tisty_flag = "plugin_api_next"))]
        let said = shown.rows;
        let rows = self.within(said);
        let now = self.marks(&rows);
        #[cfg(tisty_flag = "plugin_api_next")]
        let (asks, asked::Answered { rows, apart }) =
            (asked::any(&rows), asked::answered(self, ground, rows));
        #[cfg(not(tisty_flag = "plugin_api_next"))]
        let _ = ground;
        let unsure = now
            .into_iter()
            .filter(|(id, now)| shown.marks.get(id) != Some(now))
            .map(|(id, _)| id)
            .collect();
        Standing {
            plugin: self.record.id.clone(),
            tree,
            root: self.spot.root(),
            folder: self.spot.folder().map(|id| id.to_string()),
            rows,
            unsure,
            #[cfg(tisty_flag = "plugin_api_next")]
            asks,
            #[cfg(tisty_flag = "plugin_api_next")]
            apart,
        }
    }
}

fn stated(rows: &[TreeRow]) -> Vec<&str> {
    rows.iter()
        .flat_map(|row| match row {
            TreeRow::Doc {
                id, state: Some(_), ..
            } => vec![id.as_str()],
            row => stated(row.rows()),
        })
        .collect()
}

impl Trees {
    fn paced(&self, id: &str, most: usize, now: Instant) -> Result<(), Refused> {
        let mut all = self.begun.lock().unwrap_or_else(PoisonError::into_inner);
        let begun = all.entry(id.to_owned()).or_default();
        begun.retain(|at| now.saturating_duration_since(*at) < A_SECOND);
        if begun.len() >= most {
            return Err(Refused::Busy);
        }
        begun.push_back(now);
        Ok(())
    }
}

// Asked with the lock held, a stop that came before a plugin was forgotten never lets its page write after it.
fn keep(
    private: &Path,
    record: &Installed,
    (tree, folder): (&str, Option<FolderId>),
    shown: Shown,
    stopped: &dyn Fn() -> bool,
) -> Result<bool, Refused> {
    let _one = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    if stopped() {
        return Err(Refused::Cancelled);
    }
    let mut shelf = Shelf::read(private);
    let said = shelf.0.entry(record.id.clone()).or_default();
    if said.print != record.print {
        said.print.clone_from(&record.print);
        said.trees.clear();
        said.folders.clear();
    }
    let trees = said.of(folder);
    if trees.get(tree) == Some(&shown) {
        return Ok(false);
    }
    trees.insert(tree.to_owned(), shown);
    shelf.write(private).map_err(|_| Refused::Failed)?;
    Ok(true)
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
fn standing(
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
        record: &record,
        spot: Spot::Agents,
    };
    said.trees
        .into_iter()
        .map(|(tree, shown)| sight.standing(ground, tree, shown))
        .collect()
}

/// The rows of each folder the person gave to a plugin that is open and may put them.
fn standing_in(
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
            record,
            spot: Spot::Given(folder, given),
        };
        let trees = said.folders.remove(&folder).unwrap_or_default();
        all.extend(
            trees
                .into_iter()
                .map(|(tree, shown)| sight.standing(ground, tree, shown)),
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

fn only(private: &Path, keeps: impl Fn(&str, &Said) -> bool) {
    let _one = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let mut shelf = Shelf::read(private);
    let before = shelf.0.len();
    shelf.0.retain(|id, said| keeps(id, said));
    if shelf.0.len() != before {
        let _ = shelf.write(private);
    }
}

pub fn forget(private: &Path, id: &str) {
    only(private, |one, _| one != id);
}

struct Here<'a> {
    cache: &'a Path,
    private: &'a Path,
    state: &'a State,
}

fn show(
    trees: &Trees,
    here: &Here<'_>,
    record: &Installed,
    args: &Value,
    now: Instant,
    stopped: &dyn Fn() -> bool,
) -> Result<bool, Fault> {
    let given = Given::read(here.state, here.private, here.cache);
    // As many for each folder as for the one of the agents, or a plugin with several could not say them all at once.
    let places = given.all().filter(|(_, whose)| *whose == record.id).count();
    trees.paced(&record.id, MOST_IN_A_SECOND * places.max(1), now)?;
    let asked = TreeShow::read(args)?;
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugin_bridge::promised::taken(record, Method::TreeShow, args)?;
    let manifest = crate::plugins::kept::approved::approved_manifest(here.cache, record)
        .ok_or(Refused::Failed)?;
    let mut all = manifest.contributes.trees.iter();
    let tree = all
        .find(|one| one.id == asked.tree.as_str())
        .ok_or(Refused::Missing)?;
    fits(tree, &asked.rows)?;
    let spot = match (tree.root, asked.folder()) {
        (Stands::Agents, None) => Spot::Agents,
        // Whether it was given to another, is out of reach or is nowhere is all one to the plugin.
        (Stands::Chosen, Some(folder)) => given
            .is_of(folder, &record.id)
            .then_some(Spot::Given(folder, &given))
            .filter(|_| cards::folder_reached(here.state, record, folder))
            .ok_or(Refused::Missing)?,
        _ => return Err(Fault::invalid(FOLDER)),
    };
    let sight = Sight {
        state: here.state,
        record,
        spot,
    };
    #[cfg(tisty_flag = "plugin_api_next")]
    asked::fits(&asked.rows)?;
    let rows = sight.within(asked.rows);
    let shown = Shown {
        root: tree.root,
        marks: sight.marks(&rows),
        #[cfg(tisty_flag = "plugin_api_next")]
        asked: asked::any(&rows).then(|| rows.clone()),
        #[cfg(tisty_flag = "plugin_api_next")]
        rows: asked::without(rows),
        #[cfg(not(tisty_flag = "plugin_api_next"))]
        rows,
    };
    let place = (tree.id.as_str(), spot.folder());
    Ok(keep(here.private, record, place, shown, stopped)?)
}

pub fn call(
    app: &tauri::AppHandle,
    record: &Installed,
    args: &Value,
    stopped: &dyn Fn() -> bool,
) -> Result<Value, Fault> {
    use tauri::Manager;
    let (state, paths) = {
        let session = app.state::<Mutex<Session>>();
        let now = held(&session);
        (Arc::clone(&now.state), now.paths.clone())
    };
    let here = Here {
        cache: &paths.plugins(),
        private: &paths.private(),
        state: &state,
    };
    let trees = app.state::<Trees>();
    if show(&trees, &here, record, args, Instant::now(), stopped)? {
        let _ = ToWindow::PluginTrees.to(app, "main");
    }
    Ok(Value::Null)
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

#[cfg(test)]
#[path = "plugin_trees_test.rs"]
mod tests;
