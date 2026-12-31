//! Whether the programs a plugin names are on this computer, among those the person agreed to and saying nothing else.

use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::time::{Duration, Instant};

use serde_json::Value;
use tisty_platform::Processes;
use tisty_plugin::calls::device::{DeviceFindPrograms, DeviceProgram};
use tisty_plugin::calls::{Fault, Lacks, Listed, Refused, read};
use tisty_plugin::programs_here::{PROGRAMS, given};
use tisty_plugin::record::Installed;

use crate::platform::Current;
use crate::wiring::places::Place;

const GLANCE: Duration = Duration::from_millis(50);
const WITHIN: Duration = Duration::from_secs(3);

type Looks = dyn Fn(&PathBuf, &str) -> bool + Send + Sync;

pub(crate) fn found(
    record: &Installed,
    args: &Value,
    looking: &Looking,
    stopped: &dyn Fn() -> bool,
) -> Result<Listed<DeviceProgram>, Fault> {
    let names = named(record, args)?;
    let place = Place::here(String::new()).ok_or(Refused::Failed)?;
    let folders = place.bins.clone();
    let looks = move |folder: &PathBuf, name: &str| {
        let there = Place {
            bins: vec![folder.clone()],
            ..place.clone()
        };
        there.on_path(name).is_some_and(|at| Current.runnable(&at))
    };
    let here = there(folders, &names, Arc::new(looks), looking, WITHIN, stopped)?;
    let said = names.into_iter().map(|name| DeviceProgram {
        found: here.contains(&name),
        name,
    });
    Ok(Listed::whole(said.collect()))
}

fn named(record: &Installed, args: &Value) -> Result<Vec<String>, Fault> {
    let DeviceFindPrograms { names } = read(args)?;
    let names: Vec<String> = names.into_iter().map(|one| one.into_string()).collect();
    if names.is_empty() {
        return Err(Fault::invalid("names"));
    }
    let agreed = given(record);
    match names.iter().all(|one| agreed.contains(one.as_str())) {
        true => Ok(names),
        false => Err(Refused::Lacks(Lacks::unnamed(PROGRAMS)).into()),
    }
}

/// The folders being looked in right now, by any plugin: one that never answers holds a single thread, however often it is asked about.
#[derive(Default)]
pub(crate) struct Looking(Arc<Mutex<HashSet<PathBuf>>>);

struct Turn {
    of: Arc<Mutex<HashSet<PathBuf>>>,
    folder: PathBuf,
}

impl Looking {
    fn turn(&self, folder: &Path) -> Option<Turn> {
        let mut now = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        now.insert(folder.to_path_buf()).then(|| Turn {
            of: Arc::clone(&self.0),
            folder: folder.to_path_buf(),
        })
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let mut now = self.of.lock().unwrap_or_else(PoisonError::into_inner);
        now.remove(&self.folder);
    }
}

/// Each folder on its own, so one of a network that is gone holds back no other. A look under way cannot be ended, and is
/// not waited for either.
fn there(
    folders: Vec<PathBuf>,
    names: &[String],
    looks: Arc<Looks>,
    looking: &Looking,
    within: Duration,
    stopped: &dyn Fn() -> bool,
) -> Result<BTreeSet<String>, Refused> {
    let until = Instant::now() + within;
    let mut once = HashSet::new();
    // One said halfway would hang from wherever Tisty happens to run.
    let mut waiting: Vec<PathBuf> = folders
        .into_iter()
        .filter(|one| one.is_absolute() && once.insert(one.clone()))
        .collect();
    let mut unsaid = waiting.len() * names.len();
    let (told, heard) = mpsc::channel();
    let mut found = BTreeSet::new();
    while unsaid > 0 && !names.iter().all(|one| found.contains(one)) {
        if stopped() {
            return Err(Refused::Cancelled);
        }
        let mut busy = Vec::new();
        for folder in waiting {
            match looking.turn(&folder) {
                Some(turn) => look(turn, names.to_vec(), Arc::clone(&looks), told.clone())?,
                None => busy.push(folder),
            }
        }
        waiting = busy;
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        if let Ok(here) = heard.recv_timeout(left.min(GLANCE)) {
            unsaid -= 1;
            found.extend(here);
        }
    }
    Ok(found)
}

fn look(
    turn: Turn,
    names: Vec<String>,
    looks: Arc<Looks>,
    told: mpsc::Sender<Option<String>>,
) -> Result<(), Refused> {
    let each = move || {
        for name in names {
            let here = looks(&turn.folder, &name).then_some(name);
            if told.send(here).is_err() {
                break;
            }
        }
    };
    std::thread::Builder::new()
        .spawn(each)
        .map(drop)
        .map_err(|_| Refused::Busy)
}

#[cfg(test)]
#[path = "programs_test.rs"]
mod tests;
