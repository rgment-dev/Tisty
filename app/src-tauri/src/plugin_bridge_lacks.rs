use std::path::{Path, PathBuf};

use tisty_plugin::bridge::{Fits, LINKED, Method, holds, missing, still};
pub use tisty_plugin::calls::{Ask, By, Lacks};
use tisty_plugin::record::Installed;
use tisty_plugin::targets::{self, Bases};

use super::linked::with_bases_here;
use super::{Refused, files};
use crate::Session;
use crate::platform::{Current, Distros};
use crate::plugins::kept::os_folders::{Doors, FolderKept, kept, reached};
use crate::wiring::places::Os;

pub fn person(record: &Installed, method: Method) -> Option<Lacks> {
    person_of(record, method, &|_| true)
}

/// The same, counting only some of what the plugin asks for: its manifest may ask for one permission more than once.
pub fn person_of(record: &Installed, method: Method, fits: Fits<'_>) -> Option<Lacks> {
    if method.is_free() {
        return None;
    }
    let given = |one: &str| gives(record, one, fits);
    let ways = || std::iter::once(method.permission()).chain(method.beside().iter().copied());
    let held = match method {
        Method::LinkedAsk | Method::LinkedCheck => LINKED.iter().any(|one| given(one)),
        _ => ways().any(given),
    };
    let offered = |one: &str| record.off().iter().any(|off| off.id == one && fits(off));
    if held {
        let also = method.also().filter(|one| !holds(record, one))?;
        return Some(missing(record, also));
    }
    let askable = ways().find(|one| offered(one));
    let can = match method {
        Method::LinkedAsk | Method::LinkedCheck => LINKED.iter().any(|one| offered(one)),
        _ => askable.is_some(),
    };
    Some(Lacks {
        by: By::Person,
        permission: askable.unwrap_or(method.permission()),
        ask: match can {
            true => still(record, askable, fits),
            false => Ask::Never,
        },
    })
}

/// What a call that needs one more permission than its own says when that one is missing.
pub fn of(record: &Installed, permission: &'static str) -> Refused {
    Refused::Lacks(missing(record, permission))
}

pub fn gives(record: &Installed, permission: &str, fits: Fits<'_>) -> bool {
    let mut all = record.granted.iter().filter(|one| one.id == permission);
    all.any(|one| record.within_ceiling(one) && fits(one))
}

pub fn nowhere(method: Method) -> Option<Lacks> {
    nowhere_on(method, Current::OS)
}

fn nowhere_on(method: Method, os: Os) -> Option<Lacks> {
    (method == Method::PlatformListWsl && os != Os::Windows).then_some(Lacks {
        by: By::Nowhere,
        permission: method.permission(),
        ask: Ask::Never,
    })
}

pub fn taken_back(now: Option<&Installed>, method: Method) -> Refused {
    match now.map(|now| person(now, method)) {
        Some(Some(lacks)) => Refused::Lacks(lacks),
        Some(None) if method.permission().starts_with("linked.") => Refused::Unapproved,
        _ => Refused::Stopped,
    }
}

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
        let shut = files::shared_shut(private, shared).zip(shared);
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
#[path = "plugin_bridge_lacks_test.rs"]
mod tests;
