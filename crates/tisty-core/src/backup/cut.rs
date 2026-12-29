//! A restore cut halfway: what the copy was taking the place of is put back whole before anything opens the store.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{RESTORING, brought_back};
use crate::witness::{self, Fact, channel};
use crate::{Error, Paths, Result, store};

pub(super) const REPLACED: &str = ".replaced-";
const BEFORE: &str = "before.json";
const COPY: &str = "copy";
const NOTED: u32 = 1;

/// Why what a restore set aside is still there, told apart by what gets the person out of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    Damaged,
    Newer,
    Denied,
    Stuck,
}

#[derive(Debug)]
pub struct NotPutBack {
    pub at: PathBuf,
    pub cause: Cause,
    pub why: String,
}

impl NotPutBack {
    pub(super) fn said(at: &Path, cause: Cause, why: &impl std::fmt::Display) -> Error {
        Error::StoreNotPutBack(Self {
            at: at.to_owned(),
            cause,
            why: why.to_string(),
        })
    }

    pub(crate) fn told(&self) -> [(&'static str, Fact); 3] {
        let cause = match self.cause {
            Cause::Damaged => "damaged",
            Cause::Newer => "newer",
            Cause::Denied => "denied",
            Cause::Stuck => "stuck",
        };
        [
            ("cause", Fact::Word(cause)),
            ("at", Fact::Path(self.at.clone())),
            ("why", Fact::Why(self.why.clone())),
        ]
    }
}

impl std::fmt::Display for NotPutBack {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let so = match self.cause {
            Cause::Damaged => "the file that says how to undo it is damaged",
            Cause::Newer => "a newer Tisty began it: update Tisty on this machine",
            Cause::Denied => "this account may not open what was set aside",
            Cause::Stuck => "what was here before could not be put back",
        };
        write!(
            f,
            "a restore was cut halfway and {so}. Nothing was deleted, and opening the Tisty window says what to do"
        )
    }
}

/// What stood here before the copy. Emptied once the copy is whole in its place, and from then on nothing goes back.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Before {
    v: u32,
    had: Vec<String>,
    config: Option<String>,
}

impl Before {
    fn now(paths: &Paths, config: Option<String>) -> Self {
        let had = held(paths.data());
        Self {
            v: NOTED,
            had,
            config,
        }
    }
}

pub(super) struct Replacing {
    old: PathBuf,
    // Held for as long as it takes, so nobody puts back what is only on its way; it goes with the process.
    note: std::fs::File,
    before: Before,
}

impl Replacing {
    pub(super) fn begun(paths: &Paths, old: PathBuf) -> Result<Self> {
        let before = Before::now(paths, std::fs::read_to_string(paths.config_file()).ok());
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
        names_landed(paths, &old);
        Ok(Self { old, note, before })
    }

    pub(super) fn done(&self, paths: &Paths) -> Result<()> {
        names_landed(paths, &self.old);
        self.note.set_len(0)?;
        // Emptied is over, whatever the disk answers to this: going back from here would find nothing that says so.
        let _ = crate::counting::flushed(&self.note);
        Ok(())
    }

    pub(super) fn undone(&self, paths: &Paths) -> Result<()> {
        put_back(paths, &self.old, &self.before)?;
        self.done(paths)
    }
}

/// A power cut may keep the note as it is now and lose the moves around it, unless the disk is told of these first.
/// Windows opens no folder as a file, and its disk keeps the moves in their order.
fn names_landed(paths: &Paths, old: &Path) {
    let settings = paths.config_file();
    for at in [Some(old), Some(paths.data()), settings.parent()] {
        if let Some(Ok(folder)) = at.map(std::fs::File::open) {
            let _ = crate::counting::flushed(&folder);
        }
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

/// Whether sweeping `old` would destroy the only one there is of something. Tisty 1.61.0 and earlier left no note, and
/// where things are does not tell a restore cut halfway from one that ended: what has none is swept, as they did.
pub(super) fn holds_the_only_one(old: &Path) -> bool {
    std::fs::metadata(old.join(BEFORE)).is_ok_and(|note| note.len() > 0)
}

/// Puts back what a restore cut halfway had set aside. Asked before the settings are read and the store is opened,
/// which would otherwise begin an empty one in its place.
pub fn mended(paths: &Paths) -> Result<()> {
    for old in set_aside_in(paths.data()) {
        if !holds_the_only_one(&old) {
            continue;
        }
        if let Err(why) = by_its_note(paths, &old) {
            // Another process put it back and swept it meanwhile.
            if !there(&old) {
                continue;
            }
            witness::error(
                channel::BACKUP,
                "what a restore cut halfway set aside could not be put back, so it was left where it is",
                &[
                    ("at", Fact::Path(old.clone())),
                    ("why", Fact::Why(detail(&why))),
                ],
            );
            return Err(match why {
                Error::AlreadyRunning | Error::StoreNotPutBack(_) => why,
                why => NotPutBack::said(&old, Cause::Stuck, &why),
            });
        }
    }
    Ok(())
}

fn detail(why: &Error) -> String {
    match why {
        Error::StoreNotPutBack(left) => left.why.clone(),
        why => why.to_string(),
    }
}

fn only_one(held: &std::fs::File) -> Result<()> {
    match held.try_lock() {
        Ok(()) => Ok(()),
        Err(std::fs::TryLockError::WouldBlock) => Err(Error::AlreadyRunning),
        Err(std::fs::TryLockError::Error(why)) => Err(why.into()),
    }
}

fn understood(said: &[u8]) -> Result<Before> {
    let one: serde_json::Value = serde_json::from_slice(said)?;
    match one["v"].as_u64() {
        Some(v) if v > u64::from(NOTED) => Err(Error::UnsupportedVersion {
            version: v.try_into().unwrap_or(u32::MAX),
            device: String::new(),
        }),
        _ => Ok(serde_json::from_value(one)?),
    }
}

fn alone(old: &Path) -> bool {
    std::fs::read_dir(old)
        .is_ok_and(|mut all| all.all(|one| one.is_ok_and(|one| one.file_name() == BEFORE)))
}

fn by_its_note(paths: &Paths, old: &Path) -> Result<()> {
    let mut note = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(old.join(BEFORE))
        .map_err(|why| match why.kind() {
            std::io::ErrorKind::PermissionDenied => NotPutBack::said(old, Cause::Denied, &why),
            _ => why.into(),
        })?;
    only_one(&note)?;
    let mut said = Vec::new();
    note.read_to_end(&mut said)?;
    if said.is_empty() {
        return Ok(());
    }
    let before = match understood(&said) {
        Ok(before) => before,
        // Written whole before anything moves, so a torn one with nothing beside it says nothing did.
        Err(Error::Json(_)) if alone(old) => Before::now(paths, None),
        Err(why @ Error::UnsupportedVersion { .. }) => {
            return Err(NotPutBack::said(old, Cause::Newer, &why));
        }
        Err(why) => return Err(NotPutBack::said(old, Cause::Damaged, &why)),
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
            let gone = format!("{folder} is neither in its place nor set aside");
            return Err(std::io::Error::new(std::io::ErrorKind::NotFound, gone).into());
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
