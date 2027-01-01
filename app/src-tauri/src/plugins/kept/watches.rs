//! What the pages of every window watch, and the word that something of it moved.

use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::Value;
use tauri::{AppHandle, Manager};
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::Refused;
use tisty_plugin::watching::LINKS;

use crate::to_window::{Moved, ToWindow};

pub const MOST_OF_A_PLUGIN: usize = 64;

pub(crate) type Print = [u8; 32];

/// What a page heard last, so it is told only of what is not that. Never the words themselves.
pub(crate) struct Heard {
    pub whole: Print,
    pub items: Option<Vec<Print>>,
}

pub(crate) struct Watch {
    pub method: Method,
    pub args: Value,
    pub grows: bool,
    pub heard: Mutex<Option<Heard>>,
}

#[derive(PartialEq, Eq, Hash, Clone)]
pub(crate) struct Key {
    pub window: String,
    pub plugin: String,
    pub watch: String,
}

/// What the pages of every window watch. With nothing in it, no change costs anything.
#[derive(Default)]
pub struct Watches {
    all: Mutex<HashMap<Key, Arc<Watch>>>,
    any: AtomicBool,
    links: Mutex<HashMap<String, u8>>,
}

// One reading of the links may have been under way when it was saved, and the next one has it.
const LINKS_AFTER: u8 = 2;

impl Watches {
    fn open(&self) -> MutexGuard<'_, HashMap<Key, Arc<Watch>>> {
        self.all.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn any(&self) -> bool {
        self.any.load(Ordering::Acquire)
    }

    pub fn begin(&self, key: Key, watch: Watch) -> Result<(), Refused> {
        let mut all = self.open();
        if all.contains_key(&key) {
            return Err(Refused::Invalid);
        }
        if all.keys().filter(|one| one.plugin == key.plugin).count() >= MOST_OF_A_PLUGIN {
            return Err(Refused::Full);
        }
        self.owes_links(&key.plugin);
        all.insert(key, Arc::new(watch));
        self.any.store(true, Ordering::Release);
        Ok(())
    }

    pub fn kept(&self, key: &Key) -> Option<Arc<Watch>> {
        self.open().get(key).cloned()
    }

    pub fn plugins(&self) -> BTreeSet<String> {
        self.open().keys().map(|key| key.plugin.clone()).collect()
    }

    pub fn end(&self, gone: impl Fn(&Key) -> bool) {
        let mut all = self.open();
        all.retain(|key, _| !gone(key));
        self.any.store(!all.is_empty(), Ordering::Release);
        self.links()
            .retain(|id, _| all.keys().any(|key| key.plugin == *id));
    }

    fn links(&self) -> MutexGuard<'_, HashMap<String, u8>> {
        self.links.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn owes_links(&self, plugin: &str) {
        self.links().insert(plugin.to_owned(), LINKS_AFTER);
    }

    pub fn links_owed(&self) -> Vec<String> {
        let mut owed = self.links();
        let now = owed.keys().cloned().collect();
        owed.retain(|_, left| {
            *left -= 1;
            *left > 0
        });
        now
    }

    pub fn forget(&self, window: &str) {
        self.end(|key| key.window == window);
    }
}

pub fn wanted(app: &AppHandle) -> bool {
    app.try_state::<Watches>()
        .is_some_and(|watches| watches.any())
}

/// Says that something of `area`, the first word of the calls that write it, is no longer as it was. With a plugin, only its own.
pub fn moved(app: &AppHandle, area: &'static str, plugin: Option<&str>) {
    if wanted(app) {
        let plugin = plugin.map(str::to_owned);
        let _ = ToWindow::PluginMoved(Moved { area, plugin }).everywhere(app);
    }
}

/// The links were read again. Only who was told of a save since may find others in them.
pub fn linked(app: &AppHandle) {
    let Some(watches) = app.try_state::<Watches>() else {
        return;
    };
    for id in watches.links_owed() {
        moved(app, LINKS, Some(&id));
    }
}

#[cfg(test)]
#[path = "watches_testing.rs"]
pub mod testing;

#[cfg(test)]
#[path = "watches_test.rs"]
mod tests;
