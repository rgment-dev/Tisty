use serde::Serialize;
use tisty_core::Paths;
use tisty_plugin::record::Installed;
use tisty_plugin::targets::{self, Bases};

use super::Refused;
use super::linked::with_bases_here;
use crate::plugins::kept::os_folders::Doors;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Target {
    pub pattern: String,
    pub at: String,
    pub approved: bool,
    /// The other patterns asked with it whose yes reaches this one too.
    pub inside: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Approval {
    pub pattern: String,
    /// None when this computer has no such place now.
    pub at: Option<String>,
    /// The other approved patterns that reach this one too: taking back this one alone cuts nothing off.
    pub inside: Vec<String>,
}

// Only among what the installed package names, and only what this computer has a place for.
pub fn targets(
    named: &[String],
    approved: &[String],
    asked: Option<&[String]>,
    bases: &Bases<'_>,
    doors: &Doors,
) -> Result<Vec<Target>, Refused> {
    if asked.is_some_and(|asked| asked.iter().any(|one| !named.contains(one))) {
        return Err(Refused::Invalid);
    }
    let wanted = |one: &&String| asked.is_none_or(|asked| asked.contains(one));
    let covers = |one: &String, other: &String| targets::covers(one, other, bases.case);
    let unasked = |one: &String| {
        targets::starts(std::slice::from_ref(one), bases)
            .iter()
            .any(|(_, at)| doors.unasked(bases.home, at).is_some())
    };
    Ok(named
        .iter()
        .filter(wanted)
        .filter(|pattern| !targets::only_own(pattern, bases))
        .filter_map(|pattern| {
            let at = targets::shown(pattern, bases)?;
            Some(Target {
                pattern: pattern.clone(),
                at: at.to_string_lossy().into_owned(),
                approved: approved.iter().any(|one| covers(one, pattern)) && !unasked(pattern),
                inside: named
                    .iter()
                    .filter(wanted)
                    .filter(|one| *one != pattern && covers(one, pattern))
                    .cloned()
                    .collect(),
            })
        })
        .collect())
}

/// The same of what its installed package names, on this computer.
pub fn targets_here(
    paths: &Paths,
    record: &Installed,
    asked: Option<&[String]>,
) -> Result<Vec<Target>, Refused> {
    let manifest = crate::plugins::kept::approved::approved_manifest(&paths.plugins(), record)
        .ok_or(Refused::Failed)?;
    let doors = Doors::here(&paths.private());
    with_bases_here(|bases| targets(&manifest.linked, &record.linked, asked, bases, &doors))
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

#[cfg(test)]
#[path = "plugin_bridge_asked_test.rs"]
mod tests;
