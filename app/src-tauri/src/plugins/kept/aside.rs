use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tisty_core::api::programs::plugin_data::Slot;
use tisty_core::event::OWN;
use tisty_core::state::State;
use tisty_plugin::calls::Refused;
use tisty_plugin::own::{LARGEST_STORE, value_ok};
use tisty_plugin::record::Installed;

use crate::plugins::kept::own::{aside, held_or_failed, unread};
use crate::plugins::kept::synced::whose;

/// What hangs from something on this computer alone, and what stayed here once it no longer goes to the others. Beside
/// the store of names, which an earlier release reads and writes whole.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Aside {
    kept: BTreeMap<Slot, Here>,
    /// When a name of the store beside this one was last written, for one the other computers may have too.
    named: BTreeMap<String, Timestamp>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Here {
    pub value: Value,
    pub at: Timestamp,
}

#[derive(Serialize, Deserialize)]
struct Said {
    kept: Vec<Line>,
    named: BTreeMap<String, Timestamp>,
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
        self.kept.get(slot)
    }

    pub fn all(&self) -> impl Iterator<Item = (&Slot, &Here)> {
        self.kept.iter()
    }

    fn lines(&self) -> Vec<Line> {
        let line = |(slot, here): (&Slot, &Here)| Line {
            slot: slot.clone(),
            here: here.clone(),
        };
        self.kept.iter().map(line).collect()
    }

    /// How many it keeps and how much they take: the dates of the names count for no limit, or it would tell of them.
    fn takes(&self) -> Result<(usize, usize), Refused> {
        let bytes = serde_json::to_vec(&self.lines()).map_err(|_| Refused::Failed)?;
        Ok((self.kept.len(), bytes.len()))
    }

    fn written(&self) -> Result<Vec<u8>, Refused> {
        let said = Said {
            kept: self.lines(),
            named: self.named.clone(),
        };
        serde_json::to_vec(&said).map_err(|_| Refused::Failed)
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
    let Said { kept, named } = serde_json::from_slice(bytes).ok()?;
    let kept = kept.into_iter().map(|one| (one.slot, one.here)).collect();
    Some(Aside { kept, named })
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

/// Now, and after what the other computers have under it: the clock of one may be ahead, and this was written later.
fn after(state: &State, record: &Installed, slot: &Slot) -> Timestamp {
    let now = Timestamp::now();
    let held = state.plugin_data.drawer(&whose(record), OWN);
    let far = held.and_then(|held| held.get(slot));
    let past = far.and_then(|far| far.at.checked_add(SignedDuration::from_nanos(1)).ok());
    past.map_or(now, |past| past.max(now))
}

pub fn set(
    private: &Path,
    record: &Installed,
    state: &State,
    slot: Slot,
    value: Value,
) -> Result<(), Refused> {
    if !value_ok(&value) {
        return Err(Refused::TooBig);
    }
    changed(private, &record.id, |all| {
        // What it hung from is deleted for good, on this computer or another.
        all.kept.retain(|slot, _| {
            let gone = slot.of.as_ref().and_then(|of| of.anchor());
            !gone.is_some_and(|id| state.is_erased(id))
        });
        let was = all.takes()?;
        let at = after(state, record, &slot);
        all.kept.insert(slot, Here { value, at });
        let now = all.takes()?;
        // What came from the other computers may be past the limits already: it only may not grow.
        let over = (now.0 > MOST_KEYS && now.0 > was.0) || (now.1 > LARGEST_STORE && now.1 > was.1);
        match over {
            true => Err(Refused::Full),
            false => Ok(()),
        }
    })
}

pub fn delete(private: &Path, id: &str, slot: &Slot) -> Result<bool, Refused> {
    changed(private, id, |all| {
        if slot.of.is_none() {
            all.named.remove(&slot.key);
        }
        Ok(all.kept.remove(slot).is_some())
    })
}

/// A name written now by one that may not see the other computers' own: which of the two is the last is told by this.
pub fn dated(private: &Path, record: &Installed, state: &State, key: &str) -> Result<(), Refused> {
    if state.plugin_data.drawer(&whose(record), OWN).is_none() {
        return Ok(());
    }
    let slot = Slot {
        of: None,
        key: key.to_owned(),
    };
    let at = after(state, record, &slot);
    changed(private, &record.id, |all| {
        all.named.insert(slot.key, at);
        Ok(())
    })
}

/// What went to the person's other computers stays on this one for the plugin, once it may no longer send it: whole,
/// whatever the limits here say.
pub fn copied(private: &Path, record: &Installed, state: &State) -> Result<(), Refused> {
    let Some(held) = state.plugin_data.drawer(&whose(record), OWN) else {
        return Ok(());
    };
    changed(private, &record.id, |all| {
        for (slot, one) in held {
            let written = |all: &Aside| match slot.of {
                None => all.named.get(&slot.key).copied(),
                Some(_) => None,
            };
            let here = all.kept.get(slot).map(|here| here.at).max(written(all));
            if here.is_some_and(|at| at > one.at) {
                continue;
            }
            let here = Here {
                value: one.value.clone(),
                at: one.at,
            };
            all.kept.insert(slot.clone(), here);
        }
        Ok(())
    })
}

/// What the other computers have as new or newer is theirs to say. A name with no date is older than any.
pub fn joined(private: &Path, record: &Installed, state: &State) -> Result<(), Refused> {
    let Some(held) = state.plugin_data.drawer(&whose(record), OWN) else {
        return Ok(());
    };
    changed(private, &record.id, |all| {
        all.kept
            .retain(|slot, here| held.get(slot).is_none_or(|far| here.at > far.at));
        let dates = std::mem::take(&mut all.named);
        for (key, value) in crate::plugins::kept::own::every(private, &record.id)? {
            let Some(at) = dates.get(&key).copied() else {
                continue;
            };
            let slot = Slot { of: None, key };
            if held.get(&slot).is_some_and(|far| at > far.at) {
                all.kept.entry(slot).or_insert(Here { value, at });
            }
        }
        Ok(())
    })
}
