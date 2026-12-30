use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tisty_core::api::programs::plugin_data::Slot;
use tisty_core::event::OWN;
use tisty_core::state::State;
use tisty_plugin::calls::Refused;
use tisty_plugin::own::{LARGEST_STORE, value_ok};
use tisty_plugin::record::Installed;

use crate::plugin_own::{aside, held_or_failed, unread};
use crate::plugin_synced::whose;

/// What hangs from something on this computer alone, and what stayed here once it no longer goes to the others. Beside
/// the store of names, which an earlier release reads and writes whole.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Aside(BTreeMap<Slot, Here>);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Here {
    pub value: Value,
    pub at: Timestamp,
}

#[derive(Serialize, Deserialize)]
struct Line {
    #[serde(flatten)]
    slot: Slot,
    #[serde(flatten)]
    here: Here,
}

pub const MOST_KEYS: usize = 10_000;

static WRITING: Mutex<()> = Mutex::new(());

impl Aside {
    pub fn get(&self, slot: &Slot) -> Option<&Here> {
        self.0.get(slot)
    }

    pub fn all(&self) -> impl Iterator<Item = (&Slot, &Here)> {
        self.0.iter()
    }

    fn written(&self) -> Result<Vec<u8>, Refused> {
        let lines: Vec<Line> = self
            .0
            .iter()
            .map(|(slot, here)| Line {
                slot: slot.clone(),
                here: here.clone(),
            })
            .collect();
        serde_json::to_vec(&lines).map_err(|_| Refused::Failed)
    }
}

pub fn read(private: &Path, id: &str) -> Result<Aside, Refused> {
    let bytes = match std::fs::read(aside(private, id)) {
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(Aside::default()),
        bytes => bytes.map_err(|why| held_or_failed(why.into()))?,
    };
    Ok(told(&bytes).unwrap_or_default())
}

fn told(bytes: &[u8]) -> Option<Aside> {
    let lines: Vec<Line> = serde_json::from_slice(bytes).ok()?;
    let all = lines.into_iter().map(|one| (one.slot, one.here));
    Some(Aside(all.collect()))
}

// One that says nothing shuts no store, and it is never written over: some of it may be nowhere else.
fn set_apart(at: &Path) -> std::io::Result<()> {
    match std::fs::read(at) {
        Ok(bytes) if told(&bytes).is_none() => std::fs::rename(at, unread(at)),
        Ok(_) => Ok(()),
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(why) => Err(why),
    }
}

fn changed<T>(
    private: &Path,
    id: &str,
    change: impl FnOnce(&mut Aside) -> Result<T, Refused>,
) -> Result<T, Refused> {
    let _one = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let was = read(private, id)?;
    let mut now = was.clone();
    let said = change(&mut now)?;
    if now == was {
        return Ok(said);
    }
    let at = aside(private, id);
    let bytes = now.written()?;
    let laid = || -> tisty_core::Result<()> {
        if let Some(folder) = at.parent() {
            std::fs::create_dir_all(folder)?;
        }
        set_apart(&at)?;
        tisty_core::store::write_atomic(&at, &bytes)
    };
    laid().map_err(held_or_failed)?;
    Ok(said)
}

pub fn set(
    private: &Path,
    id: &str,
    state: &State,
    slot: Slot,
    value: Value,
) -> Result<(), Refused> {
    if !value_ok(&value) {
        return Err(Refused::TooBig);
    }
    changed(private, id, |all| {
        // What it hung from is deleted for good, on this computer or another.
        all.0.retain(|slot, _| {
            let gone = slot.of.as_ref().and_then(|of| of.anchor());
            !gone.is_some_and(|id| state.is_erased(id))
        });
        let was = (all.0.len(), all.written()?.len());
        let at = Timestamp::now();
        all.0.insert(slot, Here { value, at });
        let now = (all.0.len(), all.written()?.len());
        // What came from the other computers may be past the limits already: it only may not grow.
        let over = (now.0 > MOST_KEYS && now.0 > was.0) || (now.1 > LARGEST_STORE && now.1 > was.1);
        match over {
            true => Err(Refused::Full),
            false => Ok(()),
        }
    })
}

pub fn delete(private: &Path, id: &str, slot: &Slot) -> Result<bool, Refused> {
    changed(private, id, |all| Ok(all.0.remove(slot).is_some()))
}

/// What went to the person's other computers stays on this one for the plugin, once it may no longer send it: whole,
/// whatever the limits here say.
pub fn copied(private: &Path, record: &Installed, state: &State) -> Result<(), Refused> {
    let Some(held) = state.plugin_data.drawer(&whose(record), OWN) else {
        return Ok(());
    };
    changed(private, &record.id, |all| {
        for (slot, one) in held {
            if all.0.get(slot).is_some_and(|here| here.at > one.at) {
                continue;
            }
            let here = Here {
                value: one.value.clone(),
                at: one.at,
            };
            all.0.insert(slot.clone(), here);
        }
        Ok(())
    })
}

/// What the other computers have as new or newer is theirs to say. A name kept here has no date of its own: it is as old as
/// the last write of them all.
pub fn joined(private: &Path, record: &Installed, state: &State) -> Result<(), Refused> {
    let Some(held) = state.plugin_data.drawer(&whose(record), OWN) else {
        return Ok(());
    };
    changed(private, &record.id, |all| {
        all.0
            .retain(|slot, here| held.get(slot).is_none_or(|far| here.at > far.at));
        for (slot, value, at) in named(private, &record.id)? {
            if held.get(&slot).is_some_and(|far| at > far.at) {
                all.0.entry(slot).or_insert(Here { value, at });
            }
        }
        Ok(())
    })
}

fn named(private: &Path, id: &str) -> Result<Vec<(Slot, Value, Timestamp)>, Refused> {
    let written = std::fs::metadata(crate::plugin_own::file(private, id));
    let Some(at) = written
        .and_then(|one| one.modified())
        .ok()
        .and_then(|at| Timestamp::try_from(at).ok())
    else {
        return Ok(Vec::new());
    };
    let names = crate::plugin_own::every(private, id)?;
    let dated = names
        .into_iter()
        .map(|(key, value)| (Slot { of: None, key }, value, at));
    Ok(dated.collect())
}
