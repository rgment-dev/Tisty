//! The patterns of files outside Tisty the person approved to a plugin, as they stand on this computer.

use serde::Serialize;
use tisty_plugin::record::Installed;
use tisty_plugin::targets::{self, Bases};

use crate::plugins::kept::bases::with_bases_here;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Approval {
    pub pattern: String,
    /// None when this computer has no such place now.
    pub at: Option<String>,
    /// The other approved patterns that reach this one too: taking back this one alone cuts nothing off.
    pub inside: Vec<String>,
}

/// The first of these patterns that names nothing on this computer but Tisty's own folders.
pub fn only_own(named: &[String]) -> Option<String> {
    with_bases_here(|bases| {
        let own = |one: &&String| targets::only_own(one, bases);
        named.iter().find(own).cloned()
    })
}

pub fn linked_approved(record: &Installed) -> Vec<Approval> {
    with_bases_here(|bases| approved(record, bases))
}

/// Where each approved pattern is on this computer, for the person to see and take back.
pub fn approved(record: &Installed, bases: &Bases<'_>) -> Vec<Approval> {
    let place = |pattern: &String| Approval {
        pattern: pattern.clone(),
        at: targets::shown(pattern, bases).map(|at| at.to_string_lossy().into_owned()),
        inside: record
            .linked
            .iter()
            .filter(|one| *one != pattern && targets::covers(one, pattern, bases.case))
            .cloned()
            .collect(),
    };
    record.linked.iter().map(place).collect()
}
