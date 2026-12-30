use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde_json::Value;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::own::{Deleted, Key, StoreDelete, StoreGet, StoreList, StoreSet, Stored};
use tisty_plugin::calls::{Fault, Listed, read as told};
use tisty_plugin::own::{Kept, Own, STORE, value_ok};

use crate::plugin_bridge::{Refused, json};

#[derive(Debug, PartialEq)]
pub enum Asked {
    Get(String),
    Set(String, Value),
    Delete(String),
    Keys,
}

#[cfg(tisty_flag = "plugin_api_next")]
impl Asked {
    pub fn set(key: &str, value: Value) -> Result<Self, Refused> {
        match value_ok(&value) {
            true => Ok(Self::Set(key.to_owned(), value)),
            false => Err(Refused::TooBig),
        }
    }
}

#[cfg(tisty_flag = "plugin_api_next")]
pub fn every(
    private: &Path,
    id: &str,
) -> Result<std::collections::BTreeMap<String, Value>, Refused> {
    let own = read(&file(private, id))?;
    let keys = own.keys().into_iter();
    let all = keys.filter_map(|key| Some((key.to_owned(), own.get(key).ok()??.clone())));
    Ok(all.collect())
}

// One writer at a time: four calls of one plugin run at once, and a read-change-write must not lose another's change.
static WRITING: Mutex<()> = Mutex::new(());

// Decided before anything is read, from the call alone.
pub fn asked(method: Method, args: &Value) -> Result<Asked, Fault> {
    Ok(match method {
        Method::StoreGet => Asked::Get(told::<StoreGet>(args)?.key.0),
        Method::StoreSet => {
            let StoreSet { key, value, .. } = told(args)?;
            if !value_ok(&value) {
                return Err(Refused::TooBig.into());
            }
            Asked::Set(key.0, value)
        }
        Method::StoreDelete => Asked::Delete(told::<StoreDelete>(args)?.key.0),
        Method::StoreList => {
            told::<StoreList>(args)?;
            Asked::Keys
        }
        _ => return Err(Refused::Unknown.into()),
    })
}

pub fn file(private: &Path, id: &str) -> PathBuf {
    private.join(STORE).join(format!("{id}.json"))
}

/// What it keeps with more than a name, which the build that serves the next minor writes and any other only takes away.
pub fn aside(private: &Path, id: &str) -> PathBuf {
    private.join(STORE).join(format!("{id}.kept"))
}

/// Where one that could not be read waits, as it was.
pub fn unread(aside: &Path) -> PathBuf {
    aside.with_extension("kept-unread")
}

// A removed plugin takes its store with it: another plugin given the same id later must find it empty.
pub fn forget(private: &Path, id: &str) -> std::io::Result<()> {
    emptied(private, id)?;
    crate::plugin_talked::forget(private, id)
}

pub fn emptied(private: &Path, id: &str) -> std::io::Result<()> {
    let _one = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    gone(&file(private, id))?;
    let aside = aside(private, id);
    gone(&unread(&aside))?;
    gone(&aside)
}

fn gone(at: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(at) {
        Err(why) if why.kind() != std::io::ErrorKind::NotFound => Err(why),
        _ => Ok(()),
    }
}

// One that is there and cannot be read is never taken for an empty one: what it holds would be written over.
fn read(at: &Path) -> Result<Own, Refused> {
    match std::fs::read(at) {
        Ok(bytes) => Ok(Own::read(&bytes)),
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => Ok(Own::default()),
        Err(why) => Err(held_or_failed(why.into())),
    }
}

fn kept(at: &Path, own: &Own) -> Result<(), Refused> {
    let laid = || -> tisty_core::Result<()> {
        if let Some(folder) = at.parent() {
            std::fs::create_dir_all(folder)?;
        }
        tisty_core::store::write_atomic(at, own.written().as_ref())
    };
    laid().map_err(held_or_failed)
}

pub(crate) fn held_or_failed(why: tisty_core::Error) -> Refused {
    match why.held_open() {
        true => Refused::Busy,
        false => Refused::Failed,
    }
}

fn refused(why: Kept) -> Refused {
    match why {
        Kept::Invalid => Refused::Invalid,
        Kept::TooBig => Refused::TooBig,
        Kept::Full => Refused::Full,
    }
}

pub fn answered(private: &Path, id: &str, asked: Asked) -> Result<Value, Refused> {
    let at = file(private, id);
    match asked {
        Asked::Get(key) => {
            let own = read(&at)?;
            let value = own.get(&key).map_err(refused)?.cloned();
            json(&Stored {
                value: value.unwrap_or_default(),
            })
        }
        Asked::Keys => {
            let own = read(&at)?;
            let keys = own.keys().into_iter().map(|key| Key(key.to_owned()));
            json(&Listed::whole(keys.collect()))
        }
        Asked::Set(key, value) => {
            let _one = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
            let mut own = read(&at)?;
            own.set(&key, value).map_err(refused)?;
            kept(&at, &own)?;
            Ok(Value::Null)
        }
        Asked::Delete(key) => {
            let _one = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
            let mut own = read(&at)?;
            let deleted = own.delete(&key).map_err(refused)?;
            if deleted {
                kept(&at, &own)?;
            }
            json(&Deleted { deleted })
        }
    }
}

#[cfg(test)]
#[path = "plugin_own_test.rs"]
mod tests;
