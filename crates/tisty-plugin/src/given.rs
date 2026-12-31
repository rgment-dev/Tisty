//! What the person gave of the next minor, kept again apart from the record: an older Tisty takes out of the record what it does not know, and with this it is there when they come back.

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use crate::api::NEXT;
use crate::approved::{self, names_a_file};
use crate::covering;
use crate::permission::TABLE;
use crate::record::{Grant, Installed, REMOVED};
use crate::trust::Provenance;

/// One file per plugin, beside the records and as closed to plugins as they are.
pub const GIVEN: &str = "addon-given";

/// What the person answered to a package of 1.1.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answers {
    /// The package it was: another one is another plugin's code.
    print: String,
    #[serde(default)]
    granted: Vec<Grant>,
    #[serde(default)]
    refused: Vec<Grant>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    unasked: Vec<Grant>,
}

fn is_newer(one: &Grant) -> bool {
    !TABLE.iter().any(|rule| rule.id == one.id)
}

impl Answers {
    fn to(record: &Installed) -> Self {
        let off = record
            .declared
            .iter()
            .filter(|one| !record.has_granted(one));
        let (unasked, refused) = off.cloned().partition(|one| record.is_unasked(one));
        Self {
            print: record.print.clone(),
            granted: record.granted.clone(),
            refused,
            unasked,
        }
    }

    fn over(&self, record: &Installed) -> Installed {
        let mut before = record.clone();
        let known = |one: &&Grant| !record.granted.iter().any(|now| now.id == one.id);
        before
            .granted
            .extend(self.granted.iter().filter(known).cloned());
        before
    }

    // The last word is the person's, wherever they said it: what they took away in an older Tisty takes with it what came from there.
    fn taken_since(&self, now: &Installed, asked: &Grant) -> bool {
        let taken = |id: &str| {
            let mut declared = now.declared.iter().filter(|one| one.id == id);
            declared.any(|one| !now.has_granted(one))
                && !self
                    .refused
                    .iter()
                    .chain(&self.unasked)
                    .any(|one| one.id == id)
        };
        // What came from several stays while one of them is still on.
        let still = |id: &str| now.granted.iter().any(|one| one.id == id);
        let from = || covering::came_from(&asked.id);
        (!is_newer(asked) && taken(&asked.id)) || (!from().any(still) && from().any(taken))
    }

    /// What they said of that one, in the very same package: given, with the place they chose for it, or refused.
    pub(crate) fn of(&self, now: &Installed, print: &str, asked: &Grant) -> Option<Option<Grant>> {
        let same = |all: &[Grant]| all.iter().find(|one| one.same_reach(asked)).cloned();
        if self.print != print {
            return None;
        }
        match same(&self.granted) {
            Some(_) if self.taken_since(now, asked) => Some(None),
            Some(given) => Some(Some(Grant {
                required: asked.required,
                ..given
            })),
            None => same(&self.refused).map(|_| None),
        }
    }
}

/// What keeps a record from reaching further than the one before it did, the first of the two.
pub type Hold<'a> = &'a dyn Fn(&Installed, Installed) -> Installed;

#[derive(Debug, Default, Serialize, Deserialize)]
struct Given {
    #[serde(flatten)]
    answers: Answers,
    #[serde(default)]
    tried: bool,
    /// Of the plugin and not of one package of it.
    #[serde(default)]
    went_over: bool,
    /// The date of the last removal there was by then.
    #[serde(default)]
    last_removal: Option<u64>,
}

/// What was answered to the last version of it that was of 1.1, if any was.
pub(crate) fn answers(record: &Installed) -> Option<Answers> {
    match covering::of_the_next(record) {
        true => Some(Answers::to(record)),
        false => record.stated.answers.clone(),
    }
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
    read(cache, record).filter(|given| given.answers.print == record.print)
}

/// Writes a record with this file before it, so that nothing taken back is ever brought back. When the record is not written,
/// the file goes back to what the one on disk says, so nothing the person was told is not saved counts as answered.
pub fn beside<E: From<io::Error>>(
    cache: &Path,
    record: &Installed,
    write: impl FnOnce() -> Result<(), E>,
) -> Result<(), E> {
    let was = approved::record(cache, &record.id);
    keep(cache, record)?;
    write().inspect_err(|_| {
        let _ = match was {
            Some(was) => keep(cache, &was),
            None => forget(cache, &record.id),
        };
    })
}

fn keep(cache: &Path, record: &Installed) -> io::Result<()> {
    if !NEXT {
        return Ok(());
    }
    let last = answers(record);
    let (went_over, tried) = (last.is_some(), record.stated.tried);
    // What was answered to a version of 1.1 is never given up for what is unasked in one of 1.0 put after it.
    let unasked = last.is_none() && !record.stated.unasked.is_empty();
    let own =
        covering::of_the_next(record) || record.granted.iter().any(is_newer) || tried || unasked;
    let answers = match (own, last) {
        (true, _) => Answers::to(record),
        (false, Some(last)) => last,
        (false, None) => return forget(cache, &record.id),
    };
    let given = Given {
        answers,
        tried,
        went_over,
        last_removal: last_removal(cache),
    };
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

/// The record with what the person last gave it of 1.1 and is not in it now, as the folder its reading was held to.
pub fn recalled(record: &Installed) -> Installed {
    match &record.stated.answers {
        Some(answers) => answers.over(record),
        None => record.clone(),
    }
}

/// The record that takes the place of `was` with no person there to answer. What cannot be held is asked again.
pub fn held(was: &Installed, now: Installed, hold: Hold<'_>) -> Installed {
    held_beside(&recalled(was), now, hold)
}

fn held_beside(before: &Installed, now: Installed, hold: Hold<'_>) -> Installed {
    let given = now.granted.clone();
    let mut now = hold(before, now);
    let gone = given.into_iter().filter(|one| !now.has_granted(one));
    let gone: Vec<Grant> = gone.collect();
    now.stated.unasked.extend(gone);
    now
}

/// Puts back in the record what an older Tisty took out of it, reaching no further than it did. Tells whether it changed.
pub fn put_back(cache: &Path, record: &mut Installed, hold: Hold<'_>) -> bool {
    if !NEXT {
        return false;
    }
    let Some(given) = of_this_package(cache, record) else {
        return false;
    };
    let lost = |one: &&Grant| {
        is_newer(one)
            && record.has_declared(one)
            && !record.has_granted(one)
            && !given.answers.taken_since(record, one)
    };
    let gone: Vec<Grant> = given.answers.granted.iter().filter(lost).cloned().collect();
    let mut back = record.clone();
    back.granted.extend(gone);
    let back = held_beside(&given.answers.over(record), back, hold);
    let changed = back != *record;
    *record = back;
    changed
}

// An older Tisty that takes one of Tisty's own away leaves this file, and a mark in that folder. Whichever it took, what was
// answered before is asked again. Its date is told apart and never put in order, so a clock set ahead changes nothing.
fn last_removal(cache: &Path) -> Option<u64> {
    let folder = std::fs::metadata(cache.join(REMOVED)).ok()?;
    let since = folder.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    u64::try_from(since.as_nanos()).ok()
}

/// The record with what only this file says of it.
pub(crate) fn told(cache: &Path, mut record: Installed) -> Installed {
    if NEXT && let Some(given) = read(cache, &record) {
        let same = given.answers.print == record.print;
        record.stated.tried = given.tried && same && record.provenance == Provenance::Loose;
        if same {
            record.stated.unasked.clone_from(&given.answers.unasked);
        }
        let removed_since = given.last_removal != last_removal(cache);
        record.stated.answers = given.went_over.then(|| match removed_since {
            true => Answers::default(),
            false => given.answers,
        });
    }
    record
}

#[cfg(all(test, tisty_flag = "plugin_api_next"))]
#[path = "given_test.rs"]
mod tests;
