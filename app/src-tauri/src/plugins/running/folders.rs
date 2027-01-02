//! What the person is shown of the folders each plugin shows, and where they say which one does.

use std::path::Path;
use std::sync::{Mutex, PoisonError};

use serde::Serialize;
use tisty_core::State;
use tisty_core::model::FolderId;
use tisty_plugin::bridge::holds;
use tisty_plugin::contributes::Contributes;
use tisty_plugin::record::Installed;
use tisty_plugin::stands::Stands;
use tisty_plugin::{cards, trees};

use crate::plugins::door::folders::folder_reached;
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::carried::name_of;
use crate::plugins::kept::folders::{Given, assignable, choose, folder_of, follow};
use crate::plugins::kept::from_window::only_main;
use crate::plugins::running::open::Opened;
use crate::plugins::running::places::path_of;
use crate::{Answer, Session, held};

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
    state: &'a State,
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
            state,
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
        let up = self.state.folders.get(&folder)?.parent?;
        let (at, said) = self.given.nearest(up)?;
        Some(Above {
            name: self.state.folders.get(&at)?.name.clone(),
            by: self.shower(said?)?,
        })
    }

    fn way(&self, folder: FolderId) -> Way {
        let above = self.above(folder);
        let said = self
            .given
            .nearest(folder)
            .filter(|(at, _)| *at == folder)
            .map(|(_, said)| said);
        let by = match said {
            Some(said) => said.and_then(|id| self.shower(id)),
            None => above.as_ref().map(|one| one.by.clone()),
        };
        let shows = |by: &Shower| self.offered.iter().find(|one| one.id == by.plugin.id);
        let told = by
            .as_ref()
            .and_then(shows)
            .is_some_and(|record| folder_reached(self.state, record, folder));
        Way {
            folder: folder.to_string(),
            name: path_of(self.state, folder),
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
            .told()
            .map(|id| self.way(id))
            .filter(|way| way.own)
            .collect();
        let taken = |id: &str| chosen.iter().any(|way| way.folder == id);
        let mut free: Vec<Named> = self
            .state
            .folders
            .keys()
            .filter(|id| assignable(self.state, **id) && !self.state.folder_away(**id))
            .map(|id| Named {
                id: id.to_string(),
                name: path_of(self.state, *id),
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
        let way = sight.way(folder_of(sight.state, &folder)?);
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
#[path = "folders_test.rs"]
mod tests;
