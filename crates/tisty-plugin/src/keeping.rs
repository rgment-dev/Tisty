//! Which plugin shows each type of document and the folder of the agents: what the person chose, or Tisty's own.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::approved::{installed, went};
use crate::bridge::holds;
use crate::health::Marks;
use crate::record::Installed;
use crate::sheets::owner_of;
use crate::{cards, trees};

pub const CHOSEN: &str = "addon-sheets.json";
/// The folder of the agents, chosen for as a type of document is: who draws the card of its documents and its rows.
/// No type can be named so.
pub const FOLDER: &str = "folder:agents";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chosen {
    #[serde(default)]
    pub kinds: BTreeMap<String, Option<String>>,
    #[serde(default)]
    pub told: BTreeMap<String, BTreeSet<String>>,
    /// The kinds the person answered for. Who draws any other was written down with nothing asked.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub answered: BTreeSet<String>,
}

impl Chosen {
    pub fn read(private: &Path) -> Self {
        std::fs::read(private.join(CHOSEN))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    /// Whether it draws that kind because the person said so.
    pub fn picked(&self, kind: &str, plugin: &str) -> bool {
        let holds = self.kinds.get(kind).and_then(Option::as_deref);
        self.answered.contains(kind) && holds == Some(plugin)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub plugin: String,
    pub official: bool,
}

pub fn holder<'a>(kind: &str, chosen: &Chosen, offered: &'a [Offer]) -> Option<&'a Offer> {
    let official = || {
        let maker = |one: &&Offer| Some(one.plugin.as_str()) == owner_of(kind);
        let made = offered.iter().find(maker);
        made.or_else(|| offered.iter().find(|one| one.official))
    };
    match chosen.kinds.get(kind) {
        Some(None) if kind != FOLDER => None,
        Some(Some(id)) => offered
            .iter()
            .find(|one| one.plugin == *id)
            .or_else(official),
        // The folder of the agents always goes to one: the official, or another only once the person chose it.
        _ => official().or(match offered {
            [only] if kind != FOLDER => Some(only),
            _ => None,
        }),
    }
}

pub fn may_keep_folder(record: &Installed, card: bool, tree: bool) -> bool {
    (card && cards::may_show(record)) || (tree && holds(record, trees::PERMISSION))
}

/// Who keeps the folder of the agents on this computer, read from disk: installed, turned on and allowed to show it.
/// One that failed still does, since the person took nothing back.
pub fn folder_kept_by(cache: &Path, private: &Path, community: bool) -> Option<String> {
    folder_keeper(cache, private, community).map(|one| one.id)
}

/// The same one, with all the person approved of it.
pub fn folder_keeper(cache: &Path, private: &Path, community: bool) -> Option<Installed> {
    // Marks that do not read could hide that the directory withdrew it.
    let marks = Marks::under(cache)?;
    let all = standing(cache, community, &marks);
    let mut offered: Vec<Offer> = (all.iter())
        .filter(|one| may_keep_folder(one, true, true))
        .map(|one| Offer {
            plugin: one.id.clone(),
            official: one.is_official(),
        })
        .collect();
    offered.sort_by(|one, other| one.plugin.cmp(&other.plugin));
    let keeper = holder(FOLDER, &Chosen::read(private), &offered)?;
    all.iter().find(|one| one.id == keeper.plugin).cloned()
}

/// Every plugin the person has on, whoever keeps the folder of the agents.
pub fn all_standing(cache: &Path, community: bool) -> Vec<Installed> {
    Marks::under(cache).map_or_else(Vec::new, |marks| standing(cache, community, &marks))
}

fn standing(cache: &Path, community: bool, marks: &Marks) -> Vec<Installed> {
    let mut all = installed(cache);
    all.retain(|one| {
        (community || one.is_official()) && !went(cache, &one.id) && marks.withdrawn(one).is_none()
    });
    all
}

#[cfg(test)]
#[path = "keeping_test.rs"]
mod tests;
