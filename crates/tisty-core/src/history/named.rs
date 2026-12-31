use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{FOLDER, Told, as_kept, kept, leaf, listed, raised, shelf, stands};
use crate::docs::Door;
use crate::store::write_atomic;
use crate::veiled::{Hides, Seal, veiled};
use crate::witness::{self, Fact, channel};
use crate::{Error, Result};

// Apart from what the cut keeps, so nothing asked for can take out, hide or outlast a version of the person's.
const ASKED: &str = "asked";
const KEEPS: &str = "keeps.json";

pub const EACH_APART: jiff::SignedDuration = jiff::SignedDuration::from_mins(1);
pub const EACH_AT_MOST: usize = 100;
pub const EACH_WEIGHS_AT_MOST: u64 = 16 * 1024 * 1024;
pub const NAMED_AT_MOST: usize = 500;
/// All that one asker may have kept, of every document together.
pub const ONE_WEIGHS_AT_MOST: u64 = 64 * 1024 * 1024;

/// Somebody who asked for a version to be kept; one with a name outlives any limit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Keep {
    pub by: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub at: jiff::Timestamp,
    /// When it was last asked for, though it had a name already.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub again: Option<jiff::Timestamp>,
    /// When the version it keeps was replaced, if it was one from before: that is its place among the rest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<jiff::Timestamp>,
}

impl Keep {
    fn last(&self) -> jiff::Timestamp {
        self.again.map_or(self.at, |again| again.max(self.at))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Keeps {
    /// Who asked for each change, and on which computer: a backup carries this to others, where nobody did.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    each: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    held: BTreeMap<String, Vec<Keep>>,
}

#[derive(Debug, Clone, Copy)]
pub struct Asked<'a> {
    pub by: &'a str,
    pub name: Option<&'a str>,
    /// A version already here, by its print; what the document says now when there is none.
    pub version: Option<&'a str>,
    pub at: jiff::Timestamp,
    /// The bytes whoever asks may still take up.
    pub room: u64,
    /// Whoever asks may not read it, so no answer may turn on what it says nor on whether that was already kept.
    pub blind: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kept {
    As(String),
    NotHere,
    Full,
}

impl Keeps {
    // One that is there and cannot be read is an error: taken for none, it would be written over with every name in it.
    fn read(asked: &Path) -> Result<Self> {
        match std::fs::read(asked.join(KEEPS)) {
            Ok(said) => {
                serde_json::from_slice(&said).map_err(|e| Error::Io(std::io::Error::other(e)))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }

    fn save(&self, asked: &Path) -> Result<()> {
        raised(asked)?;
        let said = serde_json::to_vec(self).map_err(|e| Error::Io(std::io::Error::other(e)))?;
        let at = asked.join(KEEPS);
        write_atomic(&at, &said)?;
        let _ = crate::paths::ours_alone(&at);
        Ok(())
    }

    fn of(&self, print: &str, by: &str) -> Option<&Keep> {
        self.held.get(print)?.iter().find(|one| one.by == by)
    }

    fn by<'a>(&'a self, by: &'a str) -> impl Iterator<Item = (&'a String, &'a Keep)> {
        self.held
            .keys()
            .filter_map(move |print| Some((print, self.of(print, by)?)))
    }

    fn names_of(&self, by: &str) -> usize {
        self.by(by).filter(|(_, one)| one.name.is_some()).count()
    }

    fn unnamed(&self, by: &str) -> Vec<(jiff::Timestamp, String)> {
        let mut all: Vec<_> = self
            .by(by)
            .filter(|(_, keep)| keep.name.is_none())
            .map(|(print, keep)| (keep.at, print.clone()))
            .collect();
        all.sort();
        all
    }

    fn asks(&mut self, print: &str, ask: &Asked<'_>, from: Option<jiff::Timestamp>) {
        let Asked { by, name, at, .. } = *ask;
        let keeps = self.held.entry(print.to_string()).or_default();
        match keeps.iter_mut().find(|one| one.by == by) {
            Some(had) => {
                match had.name.is_none() || name.is_some() {
                    true => (had.at, had.again) = (at, None),
                    false => had.again = Some(at),
                }
                had.name = name.map(str::to_string).or(had.name.take());
                had.from = had.from.or(from);
            }
            None => keeps.push(Keep {
                by: by.to_string(),
                name: name.map(str::to_string),
                at,
                again: None,
                from,
            }),
        }
    }

    fn lets_go(&mut self, print: &str, gone: impl Fn(&Keep) -> bool) {
        if let Some(keeps) = self.held.get_mut(print) {
            keeps.retain(|one| !gone(one));
            if keeps.is_empty() {
                self.held.remove(print);
            }
        }
    }

    // Saved before any body goes: cut short between the two, it leaves a body nobody asks for, which the next walk takes.
    fn settled(&self, asked: &Path, before: &Self) -> Result<usize> {
        if self == before {
            return Ok(0);
        }
        self.save(asked)?;
        let left = before
            .held
            .keys()
            .filter(|one| !self.held.contains_key(*one));
        Ok(left.filter(|print| taken_out(asked, print)).count())
    }

    // Only what this one asked for makes room, and never the body just asked for, whatever the clock said before.
    // `twice` is what the body weighs when it takes the room of one more though it was there.
    fn rotated(&mut self, asked: &Path, by: &str, latest: &str, most: u64, twice: Option<u64>) {
        let weighs = |print: &str| weight(asked, print);
        let mut all = Vec::new();
        for (_, print) in self.unnamed(by) {
            all.push((weighs(&print), print));
        }
        let mut weigh: u64 = all.iter().map(|(bytes, _)| bytes).chain(&twice).sum();
        let mut count = all.len() + usize::from(twice.is_some());
        for (bytes, print) in all.iter().filter(|(_, print)| print != latest) {
            if count <= EACH_AT_MOST && weigh <= most {
                break;
            }
            self.lets_go(print, |one| one.by == by);
            weigh -= bytes;
            count -= 1;
        }
    }

    fn due(&self, by: &str, at: jiff::Timestamp) -> bool {
        let last = self.unnamed(by).pop();
        last.is_none_or(|(last, _)| at.duration_since(last).abs() >= EACH_APART)
    }
}

fn hides(body: &[u8]) -> bool {
    let seal = Seal::new([0; 32], "");
    std::str::from_utf8(body).is_ok_and(|text| !veiled(text, Hides::Known, &seal).found.is_empty())
}

fn weight(asked: &Path, print: &str) -> u64 {
    leaf(asked, print)
        .and_then(|at| Ok(std::fs::metadata(at)?))
        .map_or(0, |told| told.len())
}

fn taken_out(asked: &Path, print: &str) -> bool {
    leaf(asked, print).is_ok_and(|at| std::fs::remove_file(at).is_ok())
}

// With no list nobody can tell whose a body is, and some may have a name: a walk takes none of them out.
fn listed_whole(asked: &Path) -> Option<Keeps> {
    match asked.join(KEEPS).is_file() {
        true => Keeps::read(asked).ok(),
        false => None,
    }
}

fn here() -> String {
    crate::machine::here().unwrap_or_default()
}

fn body_of(shelf: &Path, print: &str) -> Option<Vec<u8>> {
    as_kept(&shelf.join(ASKED), print).or_else(|| as_kept(shelf, print))
}

/// A version of a document, whoever kept it.
pub fn read(data: &Path, id: &str, print: &str) -> Option<Vec<u8>> {
    super::adopted(data);
    body_of(&shelf(data, id).ok()?, print)
}

/// Keeps a version because somebody asked, under a name or without one; it takes the documents' lock itself.
pub fn keep(door: &(impl Door + ?Sized), data: &Path, id: &str, ask: &Asked<'_>) -> Result<Kept> {
    let _held = door.taken()?;
    super::adopting(data);
    let shelf = shelf(data, id)?;
    let body = match ask.version {
        Some(print) => match body_of(&shelf, print) {
            Some(body) => body,
            None => return Ok(Kept::NotHere),
        },
        None => crate::docs::read(&data.join("docs"), id)?.into_bytes(),
    };
    let print = crate::docs::print_of_bytes(&body);
    let asked = shelf.join(ASKED);
    let mut keeps = Keeps::read(&asked)?;
    let had = keeps.of(&print, ask.by);
    let blind = ask.blind || hides(&body);
    let names = ask.name.is_some() && (blind || had.is_none_or(|one| one.name.is_none()));
    // One without a name goes to make room and one with a name never does, so naming it is weighed again.
    let weighs = blind || had.is_none() || names;
    let crowded = names && keeps.names_of(ask.by) >= NAMED_AT_MOST;
    let bytes = match blind {
        true => crate::docs::BODY_AT_MOST,
        false => body.len() as u64,
    };
    if crowded || weighs && bytes > ask.room {
        return Ok(Kept::Full);
    }
    let from = ask
        .version
        .and_then(|print| replaced(data, id, &keeps, print));
    keeps.laid(&asked, &print, &body, (ask, from), EACH_WEIGHS_AT_MOST)?;
    Ok(Kept::As(print))
}

fn replaced(data: &Path, id: &str, keeps: &Keeps, print: &str) -> Option<jiff::Timestamp> {
    let cut = super::versions(data, id).into_iter();
    let mut cut = cut.filter(|one| one.print == print && !one.spare);
    cut.next()
        .map(|one| one.replaced)
        .or_else(|| stood(keeps.held.get(print)?))
}

// Its day is that of the version, and with none that of whoever asked last.
fn stood(keeps: &[Keep]) -> Option<jiff::Timestamp> {
    let from = keeps.iter().filter_map(|keep| keep.from).min();
    from.or_else(|| keeps.iter().map(|keep| keep.at).max())
}

impl Keeps {
    fn laid(
        &mut self,
        asked: &Path,
        print: &str,
        body: &[u8],
        (ask, from): (&Asked<'_>, Option<jiff::Timestamp>),
        most: u64,
    ) -> Result<()> {
        let before = self.clone();
        // Otherwise what goes to make room would say whether a body that hides something was already here.
        let last = self.by(ask.by).max_by_key(|(_, keep)| keep.last());
        let last = last.is_some_and(|(last, _)| last == print);
        let had = self.of(print, ask.by).is_some();
        let twice = (had && !last && hides(body)).then_some(body.len() as u64);
        if !stands(asked, print) {
            kept(asked, print, body, ask.at)?;
        }
        self.asks(print, ask, from);
        self.rotated(asked, ask.by, print, most, twice);
        let done = self.settled(asked, &before);
        if done.is_err() && !before.held.contains_key(print) {
            taken_out(asked, print);
        }
        done.map(|_| ())
    }
}

/// Called once a body the cut did not keep was written over: whoever asked for each change may still want it.
pub(super) fn passed(shelf: &Path, id: &str, print: &str, was: &[u8], at: jiff::Timestamp) {
    let asked = shelf.join(ASKED);
    let settle = || -> Result<()> {
        let mut keeps = Keeps::read(&asked)?;
        if keeps.each.is_empty() {
            return Ok(());
        }
        let here = here();
        let asking: Vec<String> = keeps
            .each
            .iter()
            .filter(|(by, on)| **on == here && keeps.due(by, at))
            .filter(|(by, _)| keeps.of(print, by).is_none_or(|one| one.name.is_none()))
            .map(|(by, _)| by.clone())
            .collect();
        for by in &asking {
            let here: u64 = keeps
                .unnamed(by)
                .iter()
                .map(|(_, print)| weight(&asked, print))
                .sum();
            // What it has here makes room for this one; what it has elsewhere does not.
            let elsewhere = shelf
                .parent()
                .map_or(0, |all| kept_by(all, by))
                .saturating_sub(here);
            let most = ONE_WEIGHS_AT_MOST.saturating_sub(elsewhere);
            if was.len() as u64 > most {
                continue;
            }
            let ask = Asked {
                by,
                name: None,
                version: None,
                at,
                room: u64::MAX,
                blind: false,
            };
            keeps.laid(
                &asked,
                print,
                was,
                (&ask, None),
                most.min(EACH_WEIGHS_AT_MOST),
            )?;
        }
        Ok(())
    };
    if let Err(e) = settle() {
        witness::warn(
            channel::STORE,
            "a version somebody asked for could not be kept",
            &[
                ("at", Fact::Id(id.to_string())),
                ("why", Fact::Why(e.to_string())),
            ],
        );
    }
}

/// Whether what each change writes over is kept for `by`, a minute apart at least; it takes the documents' lock itself.
pub fn keep_each(
    door: &(impl Door + ?Sized),
    data: &Path,
    id: &str,
    by: &str,
    on: bool,
) -> Result<()> {
    let _held = door.taken()?;
    let asked = shelf(data, id)?.join(ASKED);
    let mut keeps = Keeps::read(&asked)?;
    let before = keeps.each.clone();
    match on {
        true => keeps.each.insert(by.to_string(), here()),
        false => keeps.each.remove(by),
    };
    match keeps.each == before {
        true => Ok(()),
        false => keeps.save(&asked),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub print: String,
    pub bytes: u64,
    /// When it was replaced, or when it was asked for if the cut never kept it.
    pub at: jiff::Timestamp,
    pub keeps: Vec<Keep>,
}

impl Listed {
    /// When it was last replaced or asked for.
    pub fn last(&self) -> jiff::Timestamp {
        let keeps = self.keeps.iter().map(Keep::last);
        keeps.fold(self.at, jiff::Timestamp::max)
    }
}

/// Newest first: what the cut kept and what was asked for, never the step back alone.
pub fn all(data: &Path, id: &str) -> Result<Vec<Listed>> {
    let asked = shelf(data, id)?.join(ASKED);
    let mut keeps = Keeps::read(&asked)?;
    let mut all: Vec<Listed> = super::versions(data, id)
        .into_iter()
        .filter(|one| !one.spare)
        .map(|one| Listed {
            keeps: keeps.held.remove(&one.print).unwrap_or_default(),
            print: one.print,
            bytes: one.bytes,
            at: one.replaced,
        })
        .collect();
    all.extend(
        listed(&asked, &Told::default())
            .into_iter()
            .filter_map(|one| {
                let keeps = keeps.held.remove(&one.print)?;
                Some(Listed {
                    at: stood(&keeps)?,
                    print: one.print,
                    bytes: one.bytes,
                    keeps,
                })
            }),
    );
    all.sort_by(|a, b| b.at.cmp(&a.at).then(a.print.cmp(&b.print)));
    Ok(all)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asking {
    pub id: String,
    pub print: String,
    pub bytes: u64,
    pub keep: Keep,
}

/// All that `by` has kept, of every document: what it takes up and what the person may take out.
pub fn kept_for(data: &Path, by: &str) -> Vec<Asking> {
    let mut all = Vec::new();
    for (id, asked) in askings(data) {
        let Ok(keeps) = Keeps::read(&asked) else {
            continue;
        };
        for one in listed(&asked, &Told::default()) {
            if let Some(keep) = keeps.of(&one.print, by) {
                all.push(Asking {
                    id: id.clone(),
                    bytes: one.bytes,
                    keep: keep.clone(),
                    print: one.print,
                });
            }
        }
    }
    all
}

/// How much `by` has kept, of every document.
pub fn weighs(data: &Path, by: &str) -> u64 {
    kept_by(&data.join(FOLDER), by)
}

fn kept_by(shelves: &Path, by: &str) -> u64 {
    let of_one = |(_, asked): (String, PathBuf)| -> u64 {
        let keeps = Keeps::read(&asked).unwrap_or_default();
        keeps.by(by).map(|(print, _)| weight(&asked, print)).sum()
    };
    askings_in(shelves).map(of_one).sum()
}

fn askings(data: &Path) -> impl Iterator<Item = (String, PathBuf)> {
    askings_in(&data.join(FOLDER))
}

fn askings_in(shelves: &Path) -> impl Iterator<Item = (String, PathBuf)> + use<> {
    std::fs::read_dir(shelves)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|one| {
            let id = one.file_name().to_str()?.to_string();
            crate::docs::well_formed(&id).then(|| (id, one.path().join(ASKED)))
        })
}

/// The body stays while somebody else asks for it, and the person's own versions are never touched.
pub fn let_go(
    door: &(impl Door + ?Sized),
    data: &Path,
    id: &str,
    print: &str,
    by: &str,
) -> Result<()> {
    let _held = door.taken()?;
    let asked = shelf(data, id)?.join(ASKED);
    let before = Keeps::read(&asked)?;
    let mut keeps = before.clone();
    keeps.lets_go(print, |one| one.by == by);
    keeps.settled(&asked, &before).map(|_| ())
}

/// The person takes out a version that has a name, whoever gave it; one without a name goes on its own.
pub fn unnamed(door: &(impl Door + ?Sized), data: &Path, id: &str, print: &str) -> Result<()> {
    let _held = door.taken()?;
    let asked = shelf(data, id)?.join(ASKED);
    let before = Keeps::read(&asked)?;
    let mut keeps = before.clone();
    keeps.lets_go(print, |one| one.name.is_some());
    keeps.settled(&asked, &before).map(|_| ())
}

/// Whoever asked is gone: what it named stays, and the rest it asked for goes with it.
pub fn disowned(door: &(impl Door + ?Sized), data: &Path, by: &str) -> Result<()> {
    of_all(door, data, by, |_, keeps| {
        keeps.each.remove(by);
        for (_, print) in keeps.unnamed(by) {
            keeps.lets_go(&print, |one| one.by == by);
        }
    })
}

/// All that `by` has kept goes, with a name or without one, of one document or of every one. It is still heard on each change.
pub fn dropped(door: &(impl Door + ?Sized), data: &Path, by: &str, of: Option<&str>) -> Result<()> {
    let drops = |keeps: &mut Keeps| {
        let all: Vec<String> = keeps.by(by).map(|(print, _)| print.clone()).collect();
        for print in all {
            keeps.lets_go(&print, |one| one.by == by);
        }
    };
    let Some(id) = of else {
        return of_all(door, data, by, |_, keeps| drops(keeps));
    };
    let _held = door.taken()?;
    let asked = shelf(data, id)?.join(ASKED);
    let before = Keeps::read(&asked)?;
    let mut keeps = before.clone();
    drops(&mut keeps);
    keeps.settled(&asked, &before).map(|_| ())
}

/// The documents `by` has each change of kept.
pub fn asked_each(data: &Path, by: &str) -> Vec<String> {
    let asks = |asked: &Path| Keeps::read(asked).is_ok_and(|keeps| keeps.each.contains_key(by));
    askings(data)
        .filter(|(_, asked)| asks(asked))
        .map(|(id, _)| id)
        .collect()
}

/// Nothing more is kept on each change for `by`, but of the documents that `still` names; what it has kept stays.
pub fn stopped(
    door: &(impl Door + ?Sized),
    data: &Path,
    by: &str,
    still: impl Fn(&str) -> bool,
) -> Result<()> {
    of_all(door, data, by, |id, keeps| {
        if keeps.each.contains_key(by) && !still(id) {
            keeps.each.remove(by);
        }
    })
}

fn of_all(
    door: &(impl Door + ?Sized),
    data: &Path,
    by: &str,
    settle: impl Fn(&str, &mut Keeps),
) -> Result<()> {
    // The lock leaves a file behind, and with nothing asked there is nothing to hold it for.
    let asks = |keeps: Keeps| keeps.each.contains_key(by) || keeps.by(by).next().is_some();
    if !askings(data).any(|(_, asked)| Keeps::read(&asked).map_or(true, asks)) {
        return Ok(());
    }
    let _held = door.taken()?;
    let mut whole = Ok(());
    for (id, asked) in askings(data) {
        let settled = Keeps::read(&asked).and_then(|before| {
            let mut keeps = before.clone();
            settle(&id, &mut keeps);
            keeps.settled(&asked, &before)
        });
        // One that cannot be settled does not leave the rest with somebody who is gone.
        whole = whole.and(settled.map(|_| ()));
    }
    whole
}

/// Whether a walk has anything to take out here, told without the lock.
pub(super) fn past(shelf: &Path, limit: jiff::SignedDuration, now: jiff::Timestamp) -> bool {
    let asked = shelf.join(ASKED);
    let Some(keeps) = listed_whole(&asked) else {
        return false;
    };
    let mut held = keeps.held.values().flatten();
    held.any(|one| ended(one, limit, now))
        || listed(&asked, &Told::default())
            .iter()
            .any(|one| !keeps.held.contains_key(&one.print))
}

fn ended(keep: &Keep, limit: jiff::SignedDuration, now: jiff::Timestamp) -> bool {
    keep.name.is_none() && now.duration_since(keep.at) > limit
}

pub(super) fn pruned(shelf: &Path, limit: jiff::SignedDuration, now: jiff::Timestamp) -> usize {
    let asked = shelf.join(ASKED);
    let Some(before) = listed_whole(&asked) else {
        return 0;
    };
    let mut keeps = before.clone();
    for print in before.held.keys() {
        keeps.lets_go(print, |keep| ended(keep, limit, now));
    }
    let ended = keeps.settled(&asked, &before).unwrap_or_default();
    let nobodys = listed(&asked, &Told::default()).into_iter();
    let nobodys = nobodys.filter(|one| !before.held.contains_key(&one.print));
    ended + nobodys.filter(|one| taken_out(&asked, &one.print)).count()
}

/// The prints of what it took out; whoever asked for each change is still heard.
pub(super) fn emptied(shelf: &Path) -> Result<BTreeSet<String>> {
    let asked = shelf.join(ASKED);
    if matches!(asked.try_exists(), Ok(false)) {
        return Ok(BTreeSet::new());
    }
    let each = Keeps::read(&asked).map_or_else(|_| BTreeMap::new(), |keeps| keeps.each);
    let heard = !each.is_empty();
    let held = BTreeMap::new();
    Keeps { each, held }.save(&asked)?;
    let all = listed(&asked, &Told::default());
    let gone = all.iter().filter(|one| taken_out(&asked, &one.print));
    let gone: BTreeSet<String> = gone.map(|one| one.print.clone()).collect();
    // One that could not go now stays with a list that does not name it, so the next walk takes it.
    if !heard && gone.len() == all.len() {
        let _ = std::fs::remove_file(asked.join(KEEPS));
        let _ = std::fs::remove_dir(&asked);
    }
    Ok(gone)
}

#[cfg(test)]
#[path = "named_test.rs"]
mod tests;
