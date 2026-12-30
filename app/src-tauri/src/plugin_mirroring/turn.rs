//! One round of every mirror of every plugin on this computer, from what stands now.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tisty_core::State;
use tisty_core::api::documents::docs;
use tisty_core::api::syncing::linked::path_key;
use tisty_core::api::syncing::mirror::{
    self, Book, Desk, Due, Held, Here, Place, Stood, Union, Unread, Ways, Why, due,
};
use tisty_core::event::Whose;
use tisty_core::model::{DocId, Kept};
use tisty_plugin::bridge::holds;
use tisty_plugin::record::Installed;

use super::bringing::brought;
use crate::plugin_next::mirror::{needs, reached};
use crate::session::{Aside, Reads};
use crate::viewing::Stirred;
use crate::{Session, held};

const TURN: &str = "round.lock";
pub const BOOK: &str = "book.json";
const OUT: &str = "mirror.out";
pub const BACK: &str = "mirror.in";

/// Whether a plugin has that permission, over a document or at all.
pub type May<'a> = &'a dyn Fn(&State, &Installed, Option<&Kept>, &str) -> bool;

/// What a round asks of the app, each time anew: any of it may have changed since the last look.
pub struct Ground<'a> {
    pub session: &'a Mutex<Session>,
    pub machine: &'a str,
    /// Puts in order what has to be before anything moves, such as the notes of an earlier Tisty, and gives back the
    /// mirrors it could not. Those stand still, and no other for them.
    pub before: &'a dyn Fn(&Aside, &Path) -> BTreeSet<String>,
    /// The plugin as the person has it now, or nothing when it is off, paused, withdrawn or gone.
    pub standing: &'a dyn Fn(&Whose) -> Option<Installed>,
    pub may: May<'a>,
    /// The folder a place of it is here, once it may do there all that these ways take.
    pub places: &'a dyn Fn(&Installed, &str, Ways) -> Result<Place, Why>,
    /// Told of each document that took words from outside, for whoever has it open.
    pub wrote: &'a dyn Fn(Stirred),
}

/// Why nothing at all moves on this computer, until it is mended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stuck {
    /// What the person paused or said no to cannot be read, so it is not guessed.
    Unread,
    /// A later Tisty wrote it.
    Newer,
}

#[derive(Debug)]
pub enum Ran {
    /// Nobody keeps anything the same with anything.
    Nothing,
    /// Another Tisty is at it, so this one is still due.
    Busy,
    Stuck(Stuck),
    Done(Told),
}

#[derive(Debug, Default)]
pub struct Told {
    /// The book is not as it was, so whoever shows it reads it again.
    pub noted: bool,
    /// Whose mirrors could not be put in order, so they stand still.
    pub unready: BTreeSet<String>,
    pub stood: Vec<Stood>,
    pub held: Vec<Held>,
    /// The folders to listen to, and in each the files that count.
    pub files: BTreeMap<PathBuf, Vec<PathBuf>>,
}

/// Where the book of the mirrors is, on this computer alone.
pub fn home(paths: &tisty_core::Paths) -> PathBuf {
    paths.private().join("mirrors")
}

struct Owner {
    whose: Whose,
    union: Union,
    print: String,
}

type Owners = BTreeMap<String, Owner>;

fn owners(state: &State) -> Owners {
    let set = state.mirrors().filter_map(|one| {
        let owner = Owner {
            whose: one.whose.clone(),
            print: one.print(),
            union: one.union.clone()?,
        };
        Some((one.name(), owner))
    });
    set.collect()
}

/// The mirror and the place that `signed` put together.
fn owner_of<'o, 'f>(owners: &'o Owners, from: &'f str) -> Option<(&'o str, &'o Owner, &'f str)> {
    let (mirror, place) = from.rsplit_once('/')?;
    let (name, owner) = owners.get_key_value(mirror)?;
    Some((name, owner, place))
}

/// What the person let it do on this computer.
pub fn may(state: &State, record: &Installed, kept: Option<&Kept>, permission: &str) -> bool {
    match kept {
        Some(kept) => reached(state, record, kept, permission),
        None => holds(record, permission),
    }
}

impl Ground<'_> {
    /// Of these ways, the ones it may take.
    fn let_in(&self, state: &State, record: &Installed, ways: Ways) -> Ways {
        Ways {
            out: ways.out && (self.may)(state, record, None, OUT),
            back: ways.back && (self.may)(state, record, None, BACK),
        }
    }
}

pub fn round(ground: &Ground<'_>) -> Ran {
    let seen = Aside::of(&held(ground.session));
    if seen.state().mirrors().next().is_none() {
        return Ran::Nothing;
    }
    let home = home(seen.paths());
    let _turn = match turn(&home) {
        Ok(turn) => turn,
        Err(TryLockError::WouldBlock) => return Ran::Busy,
        Err(TryLockError::Error(_)) => return Ran::Stuck(Stuck::Unread),
    };
    let before = Book::open(&home, ground.machine);
    let unready = (ground.before)(&seen, &home);
    let mut book = match Book::open(&home, ground.machine) {
        Ok(book) => book,
        Err(Unread::Newer) => return Ran::Stuck(Stuck::Newer),
        Err(_) => return Ran::Stuck(Stuck::Unread),
    };
    let owners = owners(seen.state());
    let standing: BTreeMap<&Whose, Option<Installed>> = (owners.values())
        .map(|one| (&one.whose, (ground.standing)(&one.whose)))
        .collect();
    let of = |whose: &Whose| standing.get(whose).and_then(Option::as_ref);
    // A plugin goes to a place in as many ways as its mirrors do; each mirror is judged by its own before it writes.
    let ways = |whose: &Whose, place: Option<&str>| {
        let there = |one: &Owner| {
            let mut to = one.union.to.iter();
            place.is_none_or(|place| to.any(|to| to.place == place))
        };
        let its = (owners.values()).filter(|one| one.whose == *whose && there(one));
        its.fold(Ways::default(), |all, one| Ways {
            out: all.out || one.union.ways.out,
            back: all.back || one.union.ways.back,
        })
    };
    let docs = seen.paths().docs();
    let mut laid = due(
        &Here {
            state: seen.state(),
            root: &docs,
            cache: None,
            computer: seen.device(),
            reaches: &|whose, kept| {
                let ways = ways(whose, None);
                of(whose).is_some_and(|one| {
                    needs(ways).any(|all| (ground.may)(seen.state(), one, Some(kept), all))
                })
            },
            places: &|whose, place| {
                let record = of(whose).ok_or(Why::Paused)?;
                match ground.let_in(seen.state(), record, ways(whose, Some(place))) {
                    Ways {
                        out: false,
                        back: false,
                    } => Err(Why::Unagreed),
                    ways => (ground.places)(record, place, ways),
                }
            },
        },
        &book,
    );
    // A file that one of those goes to is not for another to take while they stand still.
    let kept: BTreeSet<String> = (laid.due.iter())
        .filter(|one| unready.contains(&one.mirror))
        .map(|one| path_key(&one.thing().at))
        .collect();
    laid.due
        .retain(|one| !kept.contains(&path_key(&one.thing().at)));
    let things: Vec<_> = laid.due.iter().map(Due::thing).collect();
    let roots = things
        .iter()
        .map(|one| (one.from.to_owned(), one.root.to_owned()))
        .collect();
    let mut table = Table {
        ground,
        owners: &owners,
        roots,
        last: None,
    };
    let stood = mirror::round(&home, &mut book, &things, &mut table);
    let mut files: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
    for one in &things {
        let all = files.entry(one.root.to_owned()).or_default();
        all.push(one.at.clone());
    }
    Ran::Done(Told {
        noted: before.is_ok_and(|before| before != book),
        unready: (owners.iter())
            .filter(|(name, _)| unready.contains(*name))
            .map(|(_, one)| one.whose.plugin.clone())
            .collect(),
        stood,
        held: laid.held,
        files,
    })
}

// Never waited for: whoever has it does all there is to do, and this one looks again later.
fn turn(home: &Path) -> Result<File, TryLockError> {
    std::fs::create_dir_all(home).map_err(TryLockError::Error)?;
    let one = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(home.join(TURN))
        .map_err(TryLockError::Error)?;
    one.try_lock()?;
    Ok(one)
}

struct Table<'a> {
    ground: &'a Ground<'a>,
    owners: &'a Owners,
    /// Where each place led when the round began.
    roots: BTreeMap<String, PathBuf>,
    /// The mirror and place last let go on: the words that come right after are through it.
    last: Option<String>,
}

impl Table<'_> {
    fn record(&self, from: &str) -> Result<(&Owner, Installed), Why> {
        let (name, owner, place) = owner_of(self.owners, from).ok_or(Why::Unread)?;
        let record = (self.ground.standing)(&owner.whose).ok_or(Why::Paused)?;
        let ways = owner.union.ways;
        let now = (self.ground.places)(&record, place, ways)?;
        if self.roots.get(from) != Some(&now.root) {
            return Err(Why::Moved);
        }
        // Another Tisty may have written since, and what it cannot read now it goes by as it was.
        let _ = crate::session::caught_up(self.ground.session);
        let state = held(self.ground.session).state.clone();
        if self.ground.let_in(&state, &record, ways) != ways {
            return Err(Why::Unagreed);
        }
        let still = (state.mirrors()).any(|one| one.name() == *name && one.print() == owner.print);
        match still {
            true => Ok((owner, record)),
            false => Err(Why::Unagreed),
        }
    }
}

impl Desk for Table<'_> {
    fn stands(&mut self, from: &str, doc: &str) -> Result<(), Why> {
        self.last = None;
        let (owner, record) = self.record(from)?;
        let ways = owner.union.ways;
        let state = held(self.ground.session).state.clone();
        let kept = (doc.parse::<DocId>().ok()).and_then(|id| state.docs.get(&id));
        let may = |kept, all| (self.ground.may)(&state, &record, Some(kept), all);
        let still = |kept| !state.held_away(kept) && needs(ways).all(|all| may(kept, all));
        if !kept.is_some_and(still) {
            return Err(Why::Moving);
        }
        self.last = Some(from.to_owned());
        Ok(())
    }

    fn bring(&mut self, doc: &str, was: &str, words: &str) -> Result<(), Why> {
        let from = self.last.take().ok_or(Why::Failed)?;
        let (_, record) = self.record(&from)?;
        let id = doc.parse::<DocId>().map_err(|_| Why::Failed)?;
        let will = docs::settled(words);
        let stirred = brought(self.ground, &record, id, &from, was, &will)?;
        (self.ground.wrote)(stirred);
        Ok(())
    }
}

#[cfg(test)]
#[path = "turn_test.rs"]
mod tests;
