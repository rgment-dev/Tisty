//! What the person is offered to draw the blocks of each language, and who they say does.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;

use serde::Serialize;
use tisty_plugin::approved;
use tisty_plugin::backing::Backs;
use tisty_plugin::bridge::holds;
use tisty_plugin::fences::open_to_any;
use tisty_plugin::record::Installed;

use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::drawers::{Chosen, set};
use crate::plugins::kept::from_window::only_main;
use crate::plugins::running::open::Opened;
use crate::{Answer, Refusal, Session, held};

const DRAWS: &str = "ui.blocks";

impl Chosen {
    pub fn kept_to_all<'a>(&self, all: impl Iterator<Item = &'a mut Opened>) {
        for one in all {
            self.kept_to(&one.id, &mut one.contributes);
        }
    }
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
    set(private, language, plugin).map_err(|_| Refusal::of("unwritable"))
}

#[tauri::command(async)]
pub fn plugin_drawers(
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, Approved>,
) -> Vec<Way> {
    let paths = held(&session).paths.clone();
    let cache = paths.plugins();
    let backs = crate::plugins::running::bundled::backs_at(&cache);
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
    let backs = crate::plugins::running::bundled::backs_at(&cache);
    choose((&cache, &paths.private()), language, plugin, &backs)
}

#[cfg(test)]
#[path = "drawers_test.rs"]
mod tests;
