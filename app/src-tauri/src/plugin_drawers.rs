//! Which plugin draws the blocks of each language that is nobody's, such as `csv` or `dot`: the one the person says, and
//! none until they do. Those of Tisty's own and those named after a plugin are not chosen here.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tisty_plugin::backing::Backs;
use tisty_plugin::bridge::holds;
use tisty_plugin::fences::{left_to_chosen, open_to_any};
use tisty_plugin::record::Installed;
use tisty_plugin::{approved, contributes::Contributes};

use crate::plugin_open::Opened;
use crate::plugin_sheets::only_main;
use crate::plugins::kept::approved::Approved;
use crate::{Answer, Refusal, Session, held, kept_choice};

const FILE: &str = "addon-blocks.json";
const DRAWS: &str = "ui.blocks";

static CHOOSING: Mutex<()> = Mutex::new(());

/// What the person said, by language: a plugin for each.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chosen {
    #[serde(default)]
    languages: BTreeMap<String, String>,
}

impl Chosen {
    pub fn read(private: &Path) -> Self {
        kept_choice::read(&private.join(FILE)).unwrap_or_default()
    }

    pub fn is_of(&self, language: &str, plugin: &str) -> bool {
        self.languages
            .get(language)
            .is_some_and(|one| one == plugin)
    }

    /// Whether a plugin draws a language, if it is one to be chosen.
    pub fn leaves(&self, language: &str, plugin: &str) -> bool {
        !open_to_any(language) || self.is_of(language, plugin)
    }

    /// Takes out of what a plugin adds the blocks the person did not have it draw.
    pub fn kept_to(&self, plugin: &str, contributes: &mut Contributes) {
        left_to_chosen(contributes, |language| self.is_of(language, plugin));
    }

    pub fn kept_to_all<'a>(&self, all: impl Iterator<Item = &'a mut Opened>) {
        for one in all {
            self.kept_to(&one.id, &mut one.contributes);
        }
    }
}

fn changed(private: &Path, change: impl FnOnce(&mut Chosen)) -> tisty_core::Result<()> {
    kept_choice::changed(&private.join(FILE), &CHOOSING, change)
}

/// Only a plugin taken away is forgotten: one turned off finds its blocks again.
pub fn forget(private: &Path, plugin: &str) -> std::io::Result<()> {
    changed(private, |chosen| {
        chosen.languages.retain(|_, one| one != plugin);
    })
    .map_err(std::io::Error::other)
}

/// The languages an installed plugin offers to draw, and may.
fn offers(cache: &Path, record: &Installed, backs: Backs<'_>) -> Vec<String> {
    let package = || approved::package(cache, record).filter(|(_, package)| backs(record, package));
    let Some((manifest, _)) = holds(record, DRAWS).then(package).flatten() else {
        return Vec::new();
    };
    let languages = manifest.contributes.blocks.into_iter();
    languages
        .map(|one| one.language)
        .filter(|one| open_to_any(one))
        .collect()
}

/// A language some open plugin offers to draw.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Way {
    language: String,
    /// Who draws it, when it is one of these.
    plugin: Option<String>,
    offered: Vec<String>,
}

fn ways(cache: &Path, private: &Path, open: &[Installed], backs: Backs<'_>) -> Vec<Way> {
    let mut offered: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for record in open {
        for language in offers(cache, record, backs) {
            offered.entry(language).or_default().push(record.id.clone());
        }
    }
    let chosen = Chosen::read(private);
    let way = |(language, offered): (String, Vec<String>)| Way {
        plugin: (offered.iter())
            .find(|one| chosen.is_of(&language, one))
            .cloned(),
        language,
        offered,
    };
    offered.into_iter().map(way).collect()
}

fn choose(
    (cache, private): (&Path, &Path),
    language: String,
    plugin: Option<String>,
    backs: Backs<'_>,
) -> Answer<()> {
    let may = |id: &String| {
        approved::record(cache, id)
            .is_some_and(|record| offers(cache, &record, backs).contains(&language))
    };
    if !plugin.as_ref().is_none_or(may) {
        return Err(Refusal::of("gone"));
    }
    changed(private, |chosen| match plugin {
        Some(id) => drop(chosen.languages.insert(language, id)),
        None => drop(chosen.languages.remove(&language)),
    })
    .map_err(|_| Refusal::of("unwritable"))
}

#[tauri::command(async)]
pub fn plugin_drawers(
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
) -> Vec<Way> {
    let paths = held(&session).paths.clone();
    let cache = paths.plugins();
    let backs = crate::plugin_bundled::backs_at(&cache);
    ways(&cache, &paths.private(), &approved.records(), &backs)
}

/// The person says who draws the blocks of a language, or nobody, which leaves them as code.
#[tauri::command(async)]
pub fn plugin_drawer_choose(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    language: String,
    plugin: Option<String>,
) -> Answer<()> {
    only_main(&window)?;
    let paths = held(&session).paths.clone();
    let cache = paths.plugins();
    let backs = crate::plugin_bundled::backs_at(&cache);
    choose((&cache, &paths.private()), language, plugin, &backs)
}

#[cfg(test)]
#[path = "plugin_drawers_test.rs"]
mod tests;
