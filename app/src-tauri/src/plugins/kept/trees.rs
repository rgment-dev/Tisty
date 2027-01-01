//! The last rows each plugin said of its trees, and which of them it may still be shown.

use std::collections::{BTreeMap, VecDeque};
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tisty_core::api::syncing::agents;
use tisty_core::model::{FolderId, Kept};
use tisty_core::paths::Paths;
use tisty_core::{DeviceId, State};
use tisty_plugin::calls::Refused;
use tisty_plugin::calls::trees::TreeRow;
use tisty_plugin::stands::Stands;

use super::folders::Given;
use super::found::doc_named;

#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) mod asked;

pub(crate) const FILE: &str = "addon-trees.json";
#[cfg(tisty_flag = "plugin_api_next")]
const ROWS: &str = "rows";
pub(crate) const A_SECOND: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Shown {
    pub root: Stands,
    pub rows: Vec<TreeRow>,
    /// What each document said when the plugin told how it stood.
    pub marks: BTreeMap<String, String>,
    /// The rows with those that ask for documents, when some do. Apart, so a Tisty that knows nothing of them still
    /// reads the rest.
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked: Option<Vec<TreeRow>>,
}

/// What the rows that ask for documents are looked for on: where the documents are, and which computer this is.
pub(crate) type Ground<'a> = (&'a Paths, &'a DeviceId);

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Said {
    pub print: String,
    pub trees: BTreeMap<String, Shown>,
    /// Those of each folder the person gave it. Apart, so a Tisty that knows nothing of them still reads the rest.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub folders: BTreeMap<FolderId, BTreeMap<String, Shown>>,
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
pub(crate) struct Shelf(pub BTreeMap<String, Said>);

impl Shelf {
    pub(crate) fn read(private: &Path) -> Self {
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

fn mark(kept: &Kept) -> String {
    let wrote = kept.wrote.map(|at| at.to_string());
    kept.print.clone().or(wrote).unwrap_or_default()
}

/// The folder the rows are of.
#[derive(Clone, Copy)]
pub(crate) enum Spot<'a> {
    Agents,
    Given(FolderId, &'a Given<'a>),
}

impl Spot<'_> {
    pub(crate) fn root(self) -> Stands {
        match self {
            Self::Agents => Stands::Agents,
            Self::Given(..) => Stands::Chosen,
        }
    }

    pub(crate) fn folder(self) -> Option<FolderId> {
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

/// What of that folder a plugin may be shown, by what whoever asks says it reaches.
pub(crate) struct Sight<'a> {
    pub state: &'a State,
    pub plugin: &'a str,
    pub spot: Spot<'a>,
    pub docs: &'a dyn Fn(&Kept) -> bool,
    pub folders: &'a dyn Fn(FolderId) -> bool,
}

impl Sight<'_> {
    fn doc(&self, id: &str) -> Option<&Kept> {
        doc_named(self.state, id).filter(|kept| self.sees(kept))
    }

    fn sees(&self, kept: &Kept) -> bool {
        kept.page_of.is_none()
            && !self.state.held_away(kept)
            && self.spot.holds(self.state, kept)
            && (self.docs)(kept)
    }

    fn folder(&self, id: &str) -> bool {
        let Some(folder) = id.parse().ok().and_then(|id| self.state.folders.get(&id)) else {
            return false;
        };
        folder.parent.is_some()
            && self.spot.holds_folder(self.state, folder.id)
            && (self.folders)(folder.id)
    }

    pub(crate) fn within(&self, rows: Vec<TreeRow>) -> Vec<TreeRow> {
        rows.into_iter()
            .filter(|row| match row {
                TreeRow::Doc { id, .. } => self.doc(id).is_some(),
                TreeRow::Folder { id, .. } => self.folder(id),
                _ => true,
            })
            .map(|row| row.holding(|rows| self.within(rows)))
            .collect()
    }

    pub(crate) fn marks(&self, rows: &[TreeRow]) -> BTreeMap<String, String> {
        stated(rows)
            .into_iter()
            .filter_map(|id| Some((id.to_owned(), mark(self.doc(id)?))))
            .collect()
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
    pub(crate) fn paced(&self, id: &str, most: usize, now: Instant) -> Result<(), Refused> {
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
pub(crate) fn keep(
    private: &Path,
    (id, print): (&str, &str),
    (tree, folder): (&str, Option<FolderId>),
    shown: Shown,
    stopped: &dyn Fn() -> bool,
) -> Result<bool, Refused> {
    let _one = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    if stopped() {
        return Err(Refused::Cancelled);
    }
    let mut shelf = Shelf::read(private);
    let said = shelf.0.entry(id.to_owned()).or_default();
    if said.print != print {
        print.clone_into(&mut said.print);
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

pub(crate) fn only(private: &Path, keeps: impl Fn(&str, &Said) -> bool) {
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
