//! Which plugin shows each folder of the person's own: theirs to say on this computer, one folder at a time.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use tisty_core::State;
use tisty_core::api::syncing::agents;
use tisty_core::model::FolderId;
use tisty_plugin::bridge::holds;
use tisty_plugin::contributes::Contributes;
use tisty_plugin::record::Installed;
use tisty_plugin::stands::Stands;
use tisty_plugin::{cards, trees};

use crate::answers::plugins::{name_of, path_of};
use crate::plugin_bridge::Approved;
use crate::plugin_bridge::cards::folder_reached;
use crate::plugin_open::Opened;
use crate::plugin_own::unread;
use crate::plugin_sheets::only_main;
use crate::{Answer, Refusal, Session, held};

const FILE: &str = "addon-places.json";

static CHOOSING: Mutex<()> = Mutex::new(());

/// What the person said of each folder: a plugin, or none for Tisty itself. One they said nothing of goes as the one
/// that holds it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chosen {
    #[serde(default)]
    folders: BTreeMap<FolderId, Option<String>>,
    /// What a later Tisty says besides, carried as it came.
    #[serde(flatten)]
    more: BTreeMap<String, serde_json::Value>,
}

impl Chosen {
    fn read(private: &Path) -> Self {
        Self::to_change(private).unwrap_or_default()
    }

    // One that is there and cannot be read now would be written over with nothing of what the person said before.
    fn to_change(private: &Path) -> std::io::Result<Self> {
        match std::fs::read(private.join(FILE)) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_default()),
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(why) => Err(why),
        }
    }

    fn write(&self, private: &Path) -> tisty_core::Result<()> {
        std::fs::create_dir_all(private)?;
        let bytes = serde_json::to_vec_pretty(self)?;
        let at = private.join(FILE);
        // One that says nothing here is never written over: what the person chose may be nowhere else.
        if std::fs::read(&at).is_ok_and(|was| serde_json::from_slice::<Self>(&was).is_err()) {
            std::fs::rename(&at, unread(&at))?;
        }
        tisty_core::store::write_atomic(&at, &bytes)
    }

    /// The nearest word on a folder, its own or that of one above it, and where it was said.
    fn nearest(&self, state: &State, from: FolderId) -> Option<(FolderId, Option<&str>)> {
        let mut walked = BTreeSet::new();
        let mut at = Some(from);
        while let Some(id) = at.filter(|id| walked.insert(*id)) {
            if let Some(said) = self.folders.get(&id) {
                return Some((id, said.as_deref()));
            }
            at = state.folders.get(&id)?.parent;
        }
        None
    }
}

/// The folders as the person gave them out, without the plugins that are not installed any more.
pub struct Given<'a> {
    state: &'a State,
    chosen: Chosen,
}

impl<'a> Given<'a> {
    pub fn read(state: &'a State, private: &Path, cache: &Path) -> Self {
        let installed = tisty_plugin::approved::installed(cache);
        Self::among(state, private, &installed)
    }

    pub(crate) fn among(state: &'a State, private: &Path, installed: &[Installed]) -> Self {
        let mut chosen = Chosen::read(private);
        chosen.folders.retain(|_, said| {
            said.as_ref()
                .is_none_or(|id| installed.iter().any(|one| one.id == *id))
        });
        Self { state, chosen }
    }

    /// Those given to a plugin, each with it. One moved into AGENTS meanwhile is of whoever keeps AGENTS.
    pub fn all(&self) -> impl Iterator<Item = (FolderId, &str)> {
        self.chosen
            .folders
            .iter()
            .filter_map(|(id, said)| Some((*id, said.as_deref()?)))
            .filter(|(id, _)| assignable(self.state, *id))
    }

    /// Whether the person has that plugin show this very folder.
    pub fn is_of(&self, folder: FolderId, plugin: &str) -> bool {
        self.all()
            .any(|(id, whose)| id == folder && whose == plugin)
    }

    /// Whether what is in a folder goes with one that was given: that is the nearest above it anything was said of.
    pub fn goes_with(&self, at: Option<FolderId>, given: FolderId) -> bool {
        at.and_then(|at| self.chosen.nearest(self.state, at))
            .is_some_and(|(whose, _)| whose == given)
    }

    /// The given folder that what is in another goes with, and the plugin it was given to.
    pub fn over(&self, at: FolderId) -> Option<(FolderId, &str)> {
        let (given, said) = self.chosen.nearest(self.state, at)?;
        let plugin = said.filter(|_| assignable(self.state, given))?;
        Some((given, plugin))
    }
}

fn changed(private: &Path, change: impl FnOnce(&mut Chosen)) -> tisty_core::Result<()> {
    let _one = CHOOSING.lock().unwrap_or_else(PoisonError::into_inner);
    let was = Chosen::to_change(private)?;
    let mut now = was.clone();
    change(&mut now);
    match now == was {
        true => Ok(()),
        false => now.write(private),
    }
}

/// Only a plugin taken away is forgotten: one turned off finds its folders again.
pub fn forget(private: &Path, plugin: &str) -> std::io::Result<()> {
    let forgotten = changed(private, |chosen| {
        chosen
            .folders
            .retain(|_, said| said.as_deref() != Some(plugin));
    });
    forgotten.map_err(std::io::Error::other)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Named {
    id: String,
    name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Shower {
    #[serde(flatten)]
    plugin: Named,
    /// Installed and turned off, it shows nothing until it is on again.
    asleep: bool,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Above {
    name: String,
    by: Shower,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Way {
    folder: String,
    name: String,
    /// Whether the person said it of this very folder, rather than of one above it.
    own: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    by: Option<Shower>,
    /// Whether who shows it may read it: only then is it told which folder it is.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    told: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    above: Option<Above>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Ways {
    offered: Vec<Named>,
    chosen: Vec<Way>,
    free: Vec<Named>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Here {
    offered: Vec<Named>,
    way: Way,
}

/// What a plugin brings for the folders the person gives it. Each part goes by its own permission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Brings {
    card: bool,
    tree: bool,
}

impl Brings {
    fn of(adds: &Contributes) -> Self {
        Self {
            card: adds.cards.iter().any(|one| one.root == Stands::Chosen),
            tree: adds.trees.iter().any(|one| one.root == Stands::Chosen),
        }
    }

    fn lets(self, record: &Installed) -> bool {
        (self.card && cards::may_show(record)) || (self.tree && holds(record, trees::PERMISSION))
    }
}

#[derive(Default)]
pub struct Folders {
    open: Mutex<Vec<(String, Brings)>>,
}

impl Folders {
    pub fn keep<'a>(&self, open: impl Iterator<Item = (&'a Installed, &'a Opened)>) {
        self.keep_those(open.map(|(record, opened)| (record, Brings::of(&opened.contributes))));
    }

    fn keep_those<'a>(&self, open: impl Iterator<Item = (&'a Installed, Brings)>) {
        *self.open.lock().unwrap_or_else(PoisonError::into_inner) = open
            .filter(|(_, brings)| brings.card || brings.tree)
            .map(|(record, brings)| (record.id.clone(), brings))
            .collect();
    }

    fn offered(&self, approved: &Approved) -> Vec<Installed> {
        let open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        open.iter()
            .filter_map(|(id, brings)| approved.record(id).filter(|record| brings.lets(record)))
            .collect()
    }
}

/// How a plugin is called in the language of the window.
type Naming<'a> = &'a dyn Fn(&Installed) -> String;

fn named(record: &Installed, naming: Naming<'_>) -> Named {
    Named {
        id: record.id.clone(),
        name: naming(record),
    }
}

struct Sight<'a> {
    given: Given<'a>,
    offered: Vec<Installed>,
    installed: Vec<Installed>,
    naming: Naming<'a>,
}

impl<'a> Sight<'a> {
    fn of(
        state: &'a State,
        private: &Path,
        offered: Vec<Installed>,
        installed: Vec<Installed>,
        naming: Naming<'a>,
    ) -> Self {
        Self {
            given: Given::among(state, private, &installed),
            offered,
            installed,
            naming,
        }
    }

    fn offers(&self) -> Vec<Named> {
        self.offered
            .iter()
            .map(|one| named(one, self.naming))
            .collect()
    }

    fn shower(&self, id: &str) -> Option<Shower> {
        let record = self.installed.iter().find(|one| one.id == id)?;
        Some(Shower {
            plugin: named(record, self.naming),
            asleep: !self.offered.iter().any(|one| one.id == id),
        })
    }

    fn above(&self, folder: FolderId) -> Option<Above> {
        let up = self.given.state.folders.get(&folder)?.parent?;
        let (at, said) = self.given.chosen.nearest(self.given.state, up)?;
        Some(Above {
            name: self.given.state.folders.get(&at)?.name.clone(),
            by: self.shower(said?)?,
        })
    }

    fn way(&self, folder: FolderId) -> Way {
        let above = self.above(folder);
        let said = self.given.chosen.folders.get(&folder);
        let by = match said {
            Some(said) => said.as_deref().and_then(|id| self.shower(id)),
            None => above.as_ref().map(|one| one.by.clone()),
        };
        let shows = |by: &Shower| self.offered.iter().find(|one| one.id == by.plugin.id);
        let told = by
            .as_ref()
            .and_then(shows)
            .is_some_and(|record| folder_reached(self.given.state, record, folder));
        Way {
            folder: folder.to_string(),
            name: path_of(self.given.state, folder),
            // Tisty said of a folder that nobody above shows is what any folder is.
            own: said.is_some_and(|said| said.is_some() || above.is_some()),
            by,
            told,
            above,
        }
    }

    fn ways(&self) -> Ways {
        let mut chosen: Vec<Way> = self
            .given
            .chosen
            .folders
            .keys()
            .filter(|id| assignable(self.given.state, **id))
            .map(|id| self.way(*id))
            .filter(|way| way.own)
            .collect();
        let taken = |id: &str| chosen.iter().any(|way| way.folder == id);
        let mut free: Vec<Named> = self
            .given
            .state
            .folders
            .keys()
            .filter(|id| assignable(self.given.state, **id) && !self.given.state.folder_away(**id))
            .map(|id| Named {
                id: id.to_string(),
                name: path_of(self.given.state, *id),
            })
            .filter(|one| !taken(&one.id))
            .collect();
        chosen.sort_by(|one, other| one.name.cmp(&other.name));
        free.sort_by(|one, other| one.name.cmp(&other.name));
        Ways {
            offered: self.offers(),
            chosen,
            free,
        }
    }
}

// The folders of the agents are kept whole by whoever keeps AGENTS, never one by one.
fn assignable(state: &State, folder: FolderId) -> bool {
    state.folders.contains_key(&folder)
        && state.shows_folder(folder)
        && !agents::holds_folder(state, folder)
}

fn folder_of(state: &State, id: &str) -> Answer<FolderId> {
    id.parse()
        .ok()
        .filter(|id| assignable(state, *id))
        .ok_or_else(|| Refusal::of("notAllowed"))
}

fn choose(
    private: &Path,
    state: &State,
    offered: &[Installed],
    folder: &str,
    plugin: Option<String>,
) -> Answer<()> {
    let folder = folder_of(state, folder)?;
    let known = |id: &String| offered.iter().any(|one| one.id == *id);
    if !plugin.as_ref().is_none_or(known) {
        return Err(Refusal::of("notAllowed"));
    }
    let up = state.folders.get(&folder).and_then(|one| one.parent);
    changed(private, |chosen| {
        let covered = up
            .and_then(|up| chosen.nearest(state, up))
            .is_some_and(|(_, said)| said.is_some());
        match plugin.is_some() || covered {
            true => chosen.folders.insert(folder, plugin),
            false => chosen.folders.remove(&folder),
        };
    })?;
    Ok(())
}

fn follow(private: &Path, state: &State, folder: &str) -> Answer<()> {
    let folder = folder_of(state, folder)?;
    changed(private, |chosen| {
        chosen.folders.remove(&folder);
    })?;
    Ok(())
}

fn seen<T>(
    app: &tauri::AppHandle,
    session: &Mutex<Session>,
    folders: &Folders,
    approved: &Approved,
    look: impl FnOnce(Sight<'_>) -> T,
) -> T {
    let (state, paths) = {
        let now = held(session);
        (std::sync::Arc::clone(&now.state), now.paths.clone())
    };
    look(Sight::of(
        &state,
        &paths.private(),
        folders.offered(approved),
        tisty_plugin::approved::installed(&paths.plugins()),
        &|record| name_of(app, session, record),
    ))
}

#[tauri::command(async)]
pub fn plugin_folders(
    app: tauri::AppHandle,
    session: tauri::State<'_, Mutex<Session>>,
    folders: tauri::State<'_, Folders>,
    approved: tauri::State<'_, Approved>,
) -> Ways {
    seen(&app, &session, &folders, &approved, |sight| sight.ways())
}

#[tauri::command(async)]
pub fn plugin_folder(
    app: tauri::AppHandle,
    session: tauri::State<'_, Mutex<Session>>,
    folders: tauri::State<'_, Folders>,
    approved: tauri::State<'_, Approved>,
    folder: String,
) -> Answer<Here> {
    seen(&app, &session, &folders, &approved, |sight| {
        let way = sight.way(folder_of(sight.given.state, &folder)?);
        Ok(Here {
            offered: sight.offers(),
            way,
        })
    })
}

#[tauri::command(async)]
pub fn plugin_folder_choose(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    folders: tauri::State<'_, Folders>,
    approved: tauri::State<'_, Approved>,
    folder: String,
    plugin: Option<String>,
) -> Answer<()> {
    only_main(&window)?;
    let offered = folders.offered(&approved);
    let (state, private) = state_of(&session);
    choose(&private, &state, &offered, &folder, plugin)
}

#[tauri::command(async)]
pub fn plugin_folder_follow(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    folder: String,
) -> Answer<()> {
    only_main(&window)?;
    let (state, private) = state_of(&session);
    follow(&private, &state, &folder)
}

fn state_of(session: &Mutex<Session>) -> (std::sync::Arc<State>, std::path::PathBuf) {
    let now = held(session);
    (std::sync::Arc::clone(&now.state), now.paths.private())
}

#[cfg(test)]
#[path = "plugin_folders_test.rs"]
mod tests;
