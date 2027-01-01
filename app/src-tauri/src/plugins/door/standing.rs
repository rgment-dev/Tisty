use std::path::{Path, PathBuf};

use tisty_plugin::bridge::Method;
use tisty_plugin::calls::{Lacks, Refused};
use tisty_plugin::record::Installed;
use tisty_plugin::targets::{self, Bases};

use super::lacks::{nowhere, person};
use crate::Session;
use crate::plugins::kept::bases::with_bases_here;
use crate::plugins::kept::os_folders::shared_shut;
use crate::plugins::kept::os_folders::{Doors, FolderKept, kept, reached};

pub fn named(
    record: &Installed,
    path: Option<&str>,
    bases: &Bases<'_>,
) -> Result<Vec<String>, Refused> {
    let Some(said) = path else {
        return Ok(record.linked.clone());
    };
    if record.linked.iter().any(|one| one == said) {
        return Ok(vec![said.to_owned()]);
    }
    let (_, at) = targets::unspelled(said, bases).ok_or(Refused::Invalid)?;
    match targets::allows(&record.linked, &at, bases) {
        true => Ok(vec![said.to_owned()]),
        false => Err(Refused::Unapproved),
    }
}

pub fn folders_of(session: &Session) -> (PathBuf, Option<PathBuf>) {
    (session.paths.private(), session.shared_now())
}

pub fn knocked(private: &Path, patterns: &[String]) {
    with_bases_here(|bases| {
        let places = targets::starts(patterns, bases);
        Doors::here(private).knock(bases.home, places.into_iter().map(|(_, at)| at));
    });
}

pub fn folders_kept(
    (private, shared): (&Path, Option<&Path>),
    record: &Installed,
    method: Option<&str>,
    path: Option<&str>,
) -> Result<Vec<FolderKept>, Refused> {
    if method.and_then(Method::named) == Some(Method::LinksGetPreview) {
        let shut = shared_shut(private, shared).zip(shared);
        return Ok(shut
            .map(|(lacks, at)| FolderKept {
                folder: at.to_string_lossy().into_owned(),
                ask: Some(lacks.ask),
            })
            .into_iter()
            .collect());
    }
    with_bases_here(|bases| {
        let names = named(record, path, bases)?;
        Ok(kept(&names, &Doors::here(private), bases))
    })
}

pub fn standing(
    record: &Installed,
    method: Method,
    path: Option<&str>,
    doors: &Doors,
    bases: &Bases<'_>,
) -> Result<Option<Lacks>, Refused> {
    if let Some(lacks) = nowhere(method).or_else(|| person(record, method)) {
        return Ok(Some(lacks));
    }
    if !method.permission().starts_with("linked.") {
        return Ok(None);
    }
    let names = named(record, path, bases)?;
    let all: Vec<Option<Lacks>> = reached(&names, doors, bases)
        .iter()
        .map(|at| doors.lacking(bases.home, at))
        .collect();
    Ok(match all.contains(&None) {
        true => None,
        false => all.into_iter().flatten().min_by_key(|one| one.ask),
    })
}

#[cfg(test)]
#[path = "standing_test.rs"]
mod tests;
