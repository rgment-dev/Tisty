//! What stays on this computer of the conversations of a plugin: that it talked, and those it can go on with.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use tisty_plugin::calls::Id;
use tisty_plugin::calls::things::Thing;

const FOLDER: &str = "plugin-talks";
const KEPT_AT_MOST: usize = 200;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Earlier {
    pub talk: Id,
    pub client: String,
    pub name: String,
    /// What the agent calls it. Never for a plugin.
    pub session: String,
    /// Whether something in it was left midway, or was going on when Tisty ended.
    #[serde(default)]
    pub cut: bool,
    pub folder: PathBuf,
    pub title: Option<String>,
    pub of: Option<Thing>,
    pub at: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Kept {
    earlier: Vec<Earlier>,
}

// One writer at a time, or one of two would lose what the other had just written.
static WRITING: Mutex<()> = Mutex::new(());

fn file(private: &Path, plugin: &str) -> PathBuf {
    private.join(FOLDER).join(format!("{plugin}.json"))
}

fn read(private: &Path, plugin: &str) -> std::io::Result<Kept> {
    match std::fs::read(file(private, plugin)) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_default()),
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => Ok(Kept::default()),
        Err(why) => Err(why),
    }
}

fn write(private: &Path, plugin: &str, with: impl FnOnce(&mut Kept)) -> std::io::Result<()> {
    let _one = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let mut kept = read(private, plugin)?;
    with(&mut kept);
    std::fs::create_dir_all(private.join(FOLDER))?;
    let bytes = serde_json::to_vec(&kept)?;
    tisty_core::store::write_atomic(&file(private, plugin), &bytes).map_err(std::io::Error::other)
}

// Known without going to disk, for every write of a plugin asks.
static TALKED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

fn known() -> std::sync::MutexGuard<'static, BTreeSet<String>> {
    TALKED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether it ever talked with an agent here, though it may do so no more: what it learned then it still has.
pub fn talked(plugin: &str) -> bool {
    known().contains(plugin)
}

/// As Tisty starts. A file being there is what says it, even one nobody can read any more.
pub fn remembered(private: &Path) {
    let all = std::fs::read_dir(private.join(FOLDER));
    let names = all.into_iter().flatten().flatten().filter_map(|one| {
        let name = one.file_name().into_string().ok()?;
        name.strip_suffix(".json").map(str::to_owned)
    });
    known().extend(names);
}

/// Said before it talks, so what it learns can never be ahead of what is known of it.
pub fn talks(private: &Path, plugin: &str) -> std::io::Result<()> {
    known().insert(plugin.to_owned());
    write(private, plugin, |_| {})
}

pub fn earlier(private: &Path, plugin: &str) -> Vec<Earlier> {
    read(private, plugin).unwrap_or_default().earlier
}

pub fn keep(private: &Path, plugin: &str, one: Earlier) -> std::io::Result<()> {
    write(private, plugin, |kept| {
        kept.earlier.retain(|other| other.talk != one.talk);
        kept.earlier.insert(0, one);
        kept.earlier.truncate(KEPT_AT_MOST);
    })
}

/// Goes with the rest of what the plugin keeps, and never before.
pub fn forget(private: &Path, plugin: &str) -> std::io::Result<()> {
    let _one = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    match std::fs::remove_file(file(private, plugin)) {
        Err(why) if why.kind() != std::io::ErrorKind::NotFound => Err(why),
        _ => {
            known().remove(plugin);
            Ok(())
        }
    }
}

#[cfg(test)]
#[path = "kept_test.rs"]
mod tests;
