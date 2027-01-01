//! The scripts a piece names, as the person knows them, and whether their yes to each holds on this computer.

use std::path::Path;

use serde::Serialize;
use tisty_core::api::programs::scripts::{self, Kept};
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
    /// They gave one, and it does not count as things are now.
    Lapsed,
}

/// What its line is written with, while the yes holds and the plugin may still have scripts kept.
pub fn key(home: &Path, record: &Installed, one: &Called) -> Option<String> {
    let key = scripts::approved_key(home, &record.id, &one.script, one.line.as_deref());
    key.filter(|_| holds(record, KEEP))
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
            yes: yes(home, record, one),
        };
        if !told.contains(&script) {
            told.push(script);
        }
    }
    told
}

fn yes(home: &Path, record: &Installed, one: &Called) -> Yes {
    if key(home, record, one).is_some() {
        return Yes::Holds;
    }
    match scripts::kept(home, &record.id, &one.script) {
        Kept::Absent => Yes::Missing,
        Kept::Here(kept) if kept.line(one.line.as_deref()).is_none() => Yes::Missing,
        Kept::Here(_) | Kept::Unread => Yes::Lapsed,
    }
}

#[cfg(test)]
#[path = "naming_test.rs"]
mod tests;
