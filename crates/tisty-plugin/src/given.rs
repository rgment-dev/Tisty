//! What the person gave of the next minor, kept again apart from the record: an older Tisty takes out of the record what it does not know, and with this it is there when they come back.

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::api::NEXT;
use crate::approved::names_a_file;
use crate::covering;
use crate::permission::TABLE;
use crate::record::{Grant, Installed};
use crate::trust::Provenance;

/// One file per plugin, beside the records and as closed to plugins as they are.
pub const GIVEN: &str = "addon-given";

#[derive(Debug, Default, Serialize, Deserialize)]
struct Given {
    /// The package it was given to: another one is another plugin's code.
    print: String,
    #[serde(default)]
    granted: Vec<Grant>,
    #[serde(default)]
    tried: bool,
    /// Of the plugin and not of one package of it.
    #[serde(default)]
    went_over: bool,
}

fn at(cache: &Path, id: &str) -> io::Result<PathBuf> {
    match names_a_file(id) {
        true => Ok(cache.join(GIVEN).join(format!("{id}.json"))),
        false => Err(ErrorKind::InvalidInput.into()),
    }
}

fn read(cache: &Path, record: &Installed) -> Option<Given> {
    let at = at(cache, &record.id).ok()?;
    let bytes = match std::fs::read(at) {
        Ok(bytes) => bytes,
        Err(why) if why.kind() == ErrorKind::NotFound => return None,
        Err(_) => Vec::new(),
    };
    // One that does not read gives nothing, and what 1.0 had is not given again over it either.
    Some(serde_json::from_slice(&bytes).unwrap_or(Given {
        went_over: true,
        ..Given::default()
    }))
}

fn of_this_package(cache: &Path, record: &Installed) -> Option<Given> {
    read(cache, record).filter(|given| given.print == record.print)
}

/// Written before the record it goes with, so that nothing taken back is ever brought back.
pub fn keep(cache: &Path, record: &Installed) -> io::Result<()> {
    if !NEXT {
        return Ok(());
    }
    let newer = |one: &&Grant| !TABLE.iter().any(|rule| rule.id == one.id);
    let given = Given {
        print: record.print.clone(),
        granted: record.granted.iter().filter(newer).cloned().collect(),
        tried: record.stated.tried,
        went_over: covering::went_over(record),
    };
    if given.granted.is_empty() && !given.tried && !given.went_over {
        return forget(cache, &record.id);
    }
    let at = at(cache, &record.id)?;
    let written = at.with_extension("incoming");
    std::fs::create_dir_all(cache.join(GIVEN))?;
    std::fs::write(&written, serde_json::to_vec_pretty(&given)?)?;
    std::fs::rename(written, at)
}

pub fn forget(cache: &Path, id: &str) -> io::Result<()> {
    match std::fs::remove_file(at(cache, id)?) {
        Err(why) if why.kind() != ErrorKind::NotFound => Err(why),
        _ => Ok(()),
    }
}

/// Puts back in the record what an older Tisty took out of it. Tells whether anything was.
pub fn put_back(cache: &Path, record: &mut Installed) -> bool {
    if !NEXT {
        return false;
    }
    let Some(given) = of_this_package(cache, record) else {
        return false;
    };
    let gone: Vec<Grant> = given
        .granted
        .into_iter()
        .filter(|one| record.has_declared(one) && !record.has_granted(one))
        .collect();
    record.granted.extend(gone.iter().cloned());
    !gone.is_empty()
}

/// The record with what only this file says of it.
pub(crate) fn told(cache: &Path, mut record: Installed) -> Installed {
    if NEXT && let Some(given) = read(cache, &record) {
        record.stated.went_over = given.went_over;
        record.stated.tried =
            record.provenance == Provenance::Loose && given.print == record.print && given.tried;
    }
    record
}

#[cfg(all(test, tisty_flag = "plugin_api_next"))]
#[path = "given_test.rs"]
mod tests;
