//! Which plugin shows each folder of the person's own: theirs to say on this computer, one folder at a time.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tisty_core::State;
use tisty_core::api::syncing::agents;
use tisty_core::model::FolderId;
use tisty_plugin::record::Installed;

use crate::{Answer, Refusal};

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
        crate::kept_choice::read(&private.join(FILE)).unwrap_or_default()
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

    pub fn among(state: &'a State, private: &Path, installed: &[Installed]) -> Self {
        let mut chosen = Chosen::read(private);
        chosen.folders.retain(|_, said| {
            said.as_ref()
                .is_none_or(|id| installed.iter().any(|one| one.id == *id))
        });
        Self { state, chosen }
    }

    /// The folders the person said anything of, for a plugin or for Tisty itself.
    pub fn told(&self) -> impl Iterator<Item = FolderId> {
        self.chosen
            .folders
            .keys()
            .copied()
            .filter(|id| assignable(self.state, *id))
    }

    /// The nearest word on a folder and where it was said, with none for Tisty itself.
    pub fn nearest(&self, from: FolderId) -> Option<(FolderId, Option<&str>)> {
        self.chosen.nearest(self.state, from)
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
    crate::kept_choice::changed(&private.join(FILE), &CHOOSING, change)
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

// The folders of the agents are kept whole by whoever keeps AGENTS, never one by one.
pub fn assignable(state: &State, folder: FolderId) -> bool {
    state.folders.contains_key(&folder)
        && state.shows_folder(folder)
        && !agents::holds_folder(state, folder)
}

pub fn folder_of(state: &State, id: &str) -> Answer<FolderId> {
    id.parse()
        .ok()
        .filter(|id| assignable(state, *id))
        .ok_or_else(|| Refusal::of("notAllowed"))
}

pub fn choose(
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

pub fn follow(private: &Path, state: &State, folder: &str) -> Answer<()> {
    let folder = folder_of(state, folder)?;
    changed(private, |chosen| {
        chosen.folders.remove(&folder);
    })?;
    Ok(())
}

#[cfg(test)]
#[path = "folders_testing.rs"]
pub(crate) mod testing;
#[cfg(test)]
#[path = "folders_test.rs"]
mod tests;
