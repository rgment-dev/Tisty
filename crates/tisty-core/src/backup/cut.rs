//! A restore cut halfway: what the copy was taking the place of is put back whole before anything opens the store.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{RESTORING, brought_back};
use crate::witness::{self, Fact, channel};
use crate::{Config, Error, Paths, Result, store};

pub(super) const REPLACED: &str = ".replaced-";
const BEFORE: &str = "before.json";
const COPY: &str = "copy";
const TURN: &str = "turn.lock";

/// What stood here before the copy. Emptied once the copy is whole in its place, and from then on nothing goes back.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Before {
    had: Vec<String>,
    config: Option<String>,
}

pub(super) struct Replacing {
    old: PathBuf,
    // Held for as long as it takes, so nobody puts back what is only on its way; it goes with the process.
    note: std::fs::File,
    before: Before,
}

impl Replacing {
    pub(super) fn begun(paths: &Paths, old: PathBuf) -> Result<Self> {
        let before = Before {
            had: held(paths.data()),
            config: std::fs::read_to_string(paths.config_file()).ok(),
        };
        std::fs::create_dir_all(&old)?;
        let mut note = std::fs::File::create(old.join(BEFORE))?;
        note.lock()?;
        let said = serde_json::to_string(&before)?;
        let told = note.write_all(said.as_bytes());
        if let Err(why) = told.and_then(|()| crate::counting::flushed(&note)) {
            // Nothing moves after this, and a full note would take back what the person does from here on.
            let _ = note.set_len(0);
            return Err(why.into());
        }
        Ok(Self { old, note, before })
    }

    pub(super) fn done(&self) -> Result<()> {
        self.note.set_len(0)?;
        // Emptied is over, whatever the disk answers to this: going back from here would find nothing that says so.
        let _ = crate::counting::flushed(&self.note);
        Ok(())
    }

    pub(super) fn undone(&self, paths: &Paths) -> Result<()> {
        put_back(paths, &self.old, &self.before)?;
        self.done()
    }
}

/// Where a restore puts the copy and what was here, by names nothing has: what an earlier one could not sweep,
/// a file of it held open, is never taken for a part of this one.
pub(super) fn free_places(data: &Path) -> (PathBuf, PathBuf) {
    let one = std::process::id();
    let named = |end: &str| {
        let at = |named: &str| data.join(format!("{named}{end}"));
        (at(RESTORING), at(REPLACED))
    };
    let ends = std::iter::once(one.to_string()).chain((1u32..).map(|n| format!("{one}-{n}")));
    let mut places = ends.map(|end| named(&end));
    places
        .find(|(staged, old)| !there(staged) && !there(old))
        .unwrap_or_else(|| named(&one.to_string()))
}

/// Counts a link too whose disk is away: it is what the person had here.
pub(super) fn there(at: &Path) -> bool {
    at.symlink_metadata().is_ok()
}

fn held(at: &Path) -> Vec<String> {
    brought_back()
        .filter(|folder| there(&at.join(folder)))
        .map(str::to_owned)
        .collect()
}

fn set_aside_in(data: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(data).into_iter().flatten().flatten();
    entries
        .filter(|one| one.file_name().to_string_lossy().starts_with(REPLACED))
        .map(|one| one.path())
        .collect()
}

// The copy that was taking the place of what `old` holds, by the number both were named with.
fn its_copy(data: &Path, old: &Path) -> Option<PathBuf> {
    let name = old.file_name()?.to_str()?;
    Some(data.join(format!("{RESTORING}{}", name.strip_prefix(REPLACED)?)))
}

/// Whether sweeping `old` would destroy what a cut restore set aside.
pub(super) fn holds_the_only_one(paths: &Paths, old: &Path) -> bool {
    match std::fs::metadata(old.join(BEFORE)) {
        Ok(note) => note.len() > 0,
        Err(_) => {
            its_copy(paths.data(), old).is_some_and(|copy| cut_with_no_note(paths, old, &copy))
        }
    }
}

// Tisty 1.61.0 and earlier left no note. Theirs set the store aside before anything, and is over once nothing of the
// copy is left to move. Both can also be the remains of two that nobody could sweep, beside a store in use.
fn cut_with_no_note(paths: &Paths, old: &Path, copy: &Path) -> bool {
    there(&old.join("store")) && !held(copy).is_empty() && !in_use(paths, old, copy)
}

// The same store as the one set aside, where it never left or where this computer wrote after the restore: a cut one
// has neither, and what another program begins in the place of a missing store has a name of its own.
fn in_use(paths: &Paths, old: &Path, copy: &Path) -> bool {
    let ours = store::peek_identity(paths.store());
    let same = ours.is_some() && ours == store::peek_identity(old.join("store"));
    let wrote_here = || {
        let config = Config::load(&paths.config_file()).ok().flatten();
        config.is_some_and(|one| there(&paths.store().join(one.device_id.0)))
    };
    same && (there(&copy.join("store")) || wrote_here())
}

/// Puts back what a restore cut halfway had set aside. Asked before the settings are read and the store is opened,
/// which would otherwise begin an empty one in its place.
pub fn mended(paths: &Paths) -> Result<()> {
    for old in set_aside_in(paths.data()) {
        if !holds_the_only_one(paths, &old) {
            continue;
        }
        if let Err(why) = in_turn(paths, &old) {
            // Another process put it back and swept it meanwhile.
            if !there(&old) {
                continue;
            }
            witness::error(
                channel::BACKUP,
                "what a restore cut halfway set aside could not be put back, so it was left where it is",
                &[
                    ("at", Fact::Path(old.clone())),
                    ("why", Fact::Why(why.to_string())),
                ],
            );
            return Err(match why {
                Error::AlreadyRunning | Error::StoreNotPutBack(_) => why,
                why => Error::StoreNotPutBack(why.to_string()),
            });
        }
    }
    Ok(())
}

// One process at a time: a late note written over what another is putting back would tell it wrong.
fn in_turn(paths: &Paths, old: &Path) -> Result<()> {
    let turn = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(old.join(TURN))?;
    only_one(&turn)?;
    if !holds_the_only_one(paths, old) {
        return Ok(());
    }
    if !there(&old.join(BEFORE)) {
        noted_late(paths.data(), old)?;
    }
    by_its_note(paths, old)
}

fn only_one(held: &std::fs::File) -> Result<()> {
    match held.try_lock() {
        Ok(()) => Ok(()),
        Err(std::fs::TryLockError::WouldBlock) => Err(Error::AlreadyRunning),
        Err(std::fs::TryLockError::Error(why)) => Err(why.into()),
    }
}

fn by_its_note(paths: &Paths, old: &Path) -> Result<()> {
    let mut note = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(old.join(BEFORE))?;
    only_one(&note)?;
    let mut said = Vec::new();
    note.read_to_end(&mut said)?;
    if said.is_empty() {
        return Ok(());
    }
    let before = match serde_json::from_slice(&said) {
        Ok(before) => before,
        // Written whole before anything moves, so a torn one says nothing did.
        Err(_) if held(old).is_empty() => Before {
            had: held(paths.data()),
            config: None,
        },
        Err(why) => return Err(why.into()),
    };
    let replacing = Replacing {
        old: old.to_owned(),
        note,
        before,
    };
    replacing.undone(paths)?;
    told(old);
    Ok(())
}

// The store is the first to leave and the first to arrive, so while the copy still holds its own nothing of it has landed,
// and once it does not, all that was here had already been set aside.
fn noted_late(data: &Path, old: &Path) -> Result<()> {
    let landing = its_copy(data, old).is_some_and(|copy| !there(&copy.join("store")));
    let mut had = held(old);
    if !landing {
        had.extend(held(data));
    }
    let before = Before { had, config: None };
    // Whole or not at all: something is set aside already, and an empty note would say it is over.
    store::write_atomic(
        &old.join(BEFORE),
        serde_json::to_string(&before)?.as_bytes(),
    )
}

fn told(old: &Path) {
    witness::warn(
        channel::BACKUP,
        "a restore was cut halfway, so everything went back to how it was before it",
        &[("at", Fact::Path(old.to_owned()))],
    );
}

// Every step can be cut too: asked again, it goes on from where it was.
fn put_back(paths: &Paths, old: &Path, before: &Before) -> Result<()> {
    for folder in brought_back() {
        let (kept, place) = (old.join(folder), paths.data().join(folder));
        let had = before.had.iter().any(|one| one == folder);
        if there(&place) && (there(&kept) || !had) {
            let aside = old.join(COPY).join(folder);
            let _ = std::fs::remove_dir_all(&aside);
            std::fs::create_dir_all(old.join(COPY))?;
            std::fs::rename(&place, &aside)?;
        }
        crate::cache::seam("putting back");
        if there(&kept) {
            std::fs::rename(&kept, &place)?;
        }
        if had && !there(&place) {
            return Err(Error::StoreNotPutBack(folder.to_owned()));
        }
    }
    crate::cache::seam("putting back");
    // Written only if it moved: a file nobody can write now is no reason to stay closed when it says the same.
    if let Some(config) = &before.config
        && std::fs::read(paths.config_file()).ok().as_deref() != Some(config.as_bytes())
    {
        store::write_atomic(&paths.config_file(), config.as_bytes())?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "cut_test.rs"]
mod tests;
