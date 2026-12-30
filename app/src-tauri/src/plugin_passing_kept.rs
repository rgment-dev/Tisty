//! What the person wants done, from now on, with the passwords found in one place a plugin reads.

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};

use super::Word;
use super::readers::Readers;

/// As `Paths::plugin_passing` has it.
const KEPT: &str = "addon-passing";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    pub word: Word,
    /// What the place is called, for the person to know it by.
    pub title: String,
    /// Where it led then. Another one that takes its name is another place.
    pub mark: String,
    /// Who could read them when they said so.
    pub readers: Readers,
}

type All = BTreeMap<String, Kept>;

fn file(private: &Path, id: &str) -> PathBuf {
    private.join(KEPT).join(format!("{id}.json"))
}

static WRITING: Mutex<()> = Mutex::new(());

fn alone() -> MutexGuard<'static, ()> {
    WRITING.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn all(private: &Path, id: &str) -> std::io::Result<All> {
    match std::fs::read(file(private, id)) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(Into::into),
        Err(why) if why.kind() == ErrorKind::NotFound => Ok(All::new()),
        Err(why) => Err(why),
    }
}

fn changed(private: &Path, id: &str, change: impl FnOnce(&mut All)) -> std::io::Result<()> {
    let _one = alone();
    // Nothing is lost with one that cannot be read: the person is asked again.
    let mut kept = all(private, id).unwrap_or_default();
    change(&mut kept);
    std::fs::create_dir_all(private.join(KEPT))?;
    tisty_core::store::write_atomic(&file(private, id), &serde_json::to_vec(&kept)?)
        .map_err(std::io::Error::other)
}

pub fn keep(private: &Path, id: &str, place: &str, one: Kept) -> std::io::Result<()> {
    changed(private, id, |all| drop(all.insert(place.to_owned(), one)))
}

pub fn let_go(private: &Path, id: &str, place: &str) -> std::io::Result<()> {
    match all(private, id) {
        Ok(all) if !all.contains_key(place) => Ok(()),
        _ => changed(private, id, |all| drop(all.remove(place))),
    }
}

/// What was said of that place, while it is the same one. «As it is» holds only while nobody new could read it, nor by
/// a new way, and is forgotten the first time that is not so.
pub fn said(private: &Path, id: &str, place: &str, mark: &str, now: &Readers) -> Option<Word> {
    let one = all(private, id).ok()?.remove(place)?;
    let holds = one.word != Word::AsIs || (!now.may_send() && now.within(&one.readers));
    if one.mark == mark && holds {
        return Some(one.word);
    }
    let _ = let_go(private, id, place);
    None
}

/// A removed plugin takes it along: another one with its id is asked about anew.
pub fn forget(private: &Path, id: &str) -> std::io::Result<()> {
    let _one = alone();
    match std::fs::remove_file(file(private, id)) {
        Err(why) if why.kind() != ErrorKind::NotFound => Err(why),
        _ => Ok(()),
    }
}

#[cfg(test)]
#[path = "plugin_passing_kept_test.rs"]
mod tests;
