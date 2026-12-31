//! Whether the programs a plugin names are on this computer, among those the person agreed to and saying nothing else.

use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use serde_json::Value;
use tisty_plugin::calls::device::{DeviceFindPrograms, DeviceProgram};
use tisty_plugin::calls::{Fault, Lacks, Listed, Refused, read};
use tisty_plugin::programs_here::{PROGRAMS, given};
use tisty_plugin::record::Installed;

use crate::wiring::places::Place;

const GLANCE: Duration = Duration::from_millis(50);
const WITHIN: Duration = Duration::from_secs(3);

type Looks = dyn Fn(&PathBuf, &str) -> bool + Send + Sync;

pub(crate) fn found(
    record: &Installed,
    args: &Value,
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
        there.runs(name)
    };
    let here = there(folders, &names, Arc::new(looks), WITHIN, stopped)?;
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

/// Each folder on its own, so one of a network that is gone holds back no other. A look under way cannot be ended, and is
/// not waited for either.
fn there(
    folders: Vec<PathBuf>,
    names: &[String],
    looks: Arc<Looks>,
    within: Duration,
    stopped: &dyn Fn() -> bool,
) -> Result<BTreeSet<String>, Refused> {
    let until = Instant::now() + within;
    let mut once = HashSet::new();
    let (told, heard) = mpsc::channel();
    // One said halfway would hang from wherever Tisty happens to run.
    let whole = folders.into_iter().filter(|one| one.is_absolute());
    for folder in whole.filter(|one| once.insert(one.clone())) {
        let (told, looks, names) = (told.clone(), Arc::clone(&looks), names.to_vec());
        let look = move || {
            let here = names.into_iter().filter(|one| looks(&folder, one));
            told.send(here.collect::<Vec<_>>())
        };
        std::thread::Builder::new()
            .spawn(look)
            .map_err(|_| Refused::Busy)?;
    }
    drop(told);
    let mut found = BTreeSet::new();
    while !names.iter().all(|one| found.contains(one)) {
        if stopped() {
            return Err(Refused::Cancelled);
        }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        match heard.recv_timeout(left.min(GLANCE)) {
            Ok(here) => found.extend(here),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    Ok(found)
}

#[cfg(test)]
#[path = "programs_test.rs"]
mod tests;
