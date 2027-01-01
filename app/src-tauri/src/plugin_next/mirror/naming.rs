//! The scripts a piece names, as the person knows them, and whether their yes to each holds on this computer.

use std::path::Path;

use serde::Serialize;
use tisty_core::api::programs::scripts::{self, State};
use tisty_core::api::syncing::mirror::Called;
use tisty_plugin::bridge::holds;
use tisty_plugin::record::Installed;

use crate::plugins::kept::scripts::KEEP;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ShownScript {
    pub name: String,
    /// Which of its lines, for one that has several.
    pub line: Option<String>,
    pub yes: Yes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Yes {
    Holds,
    /// The person gave none here to that line of it.
    Missing,
    /// It is no longer as they approved it, and takes another yes.
    Lapsed,
    /// They approved it and nothing is to be asked again, though it cannot run as things are now.
    Stopped,
}

/// What its line is written with, or why it has none.
pub fn key(home: &Path, record: &Installed, one: &Called) -> Result<String, Yes> {
    let key = scripts::approved_key(home, &record.id, &one.script, one.line.as_deref());
    let key = key.map_err(|why| match why {
        None => Yes::Missing,
        Some(State::Changed | State::Unread | State::PlaceTaken) => Yes::Lapsed,
        Some(_) => Yes::Stopped,
    })?;
    match holds(record, KEEP) {
        true => Ok(key),
        false => Err(Yes::Stopped),
    }
}

pub fn shown<'a>(
    home: &Path,
    record: &Installed,
    all: impl IntoIterator<Item = &'a Called>,
) -> Vec<ShownScript> {
    let mut told = Vec::new();
    for one in all {
        let script = ShownScript {
            name: one.script.clone(),
            line: one.line.clone(),
            yes: key(home, record, one).err().unwrap_or(Yes::Holds),
        };
        if !told.contains(&script) {
            told.push(script);
        }
    }
    told
}

#[cfg(test)]
#[path = "naming_test.rs"]
mod tests;
