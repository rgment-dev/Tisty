//! Which plugin draws the blocks of each language that is nobody's, such as `csv` or `dot`: the one the person says, and
//! none until they do. Those of Tisty's own and those named after a plugin are not chosen here.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tisty_plugin::contributes::Contributes;
use tisty_plugin::fences::{left_to_chosen, open_to_any};

use crate::kept_choice;

const FILE: &str = "addon-blocks.json";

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
}

fn changed(private: &Path, change: impl FnOnce(&mut Chosen)) -> tisty_core::Result<()> {
    kept_choice::changed(&private.join(FILE), &CHOOSING, change)
}

/// Keeps who draws a language, or that nobody does.
pub fn set(private: &Path, language: String, plugin: Option<String>) -> tisty_core::Result<()> {
    changed(private, |chosen| match plugin {
        Some(id) => drop(chosen.languages.insert(language, id)),
        None => drop(chosen.languages.remove(&language)),
    })
}

/// Only a plugin taken away is forgotten: one turned off finds its blocks again.
pub fn forget(private: &Path, plugin: &str) -> std::io::Result<()> {
    changed(private, |chosen| {
        chosen.languages.retain(|_, one| one != plugin);
    })
    .map_err(std::io::Error::other)
}
