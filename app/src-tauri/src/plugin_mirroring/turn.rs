//! One round of every mirror of every plugin on this computer, from what stands now.

use std::collections::BTreeMap;
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tisty_core::State;
use tisty_core::api::documents::docs;
use tisty_core::api::syncing::linked::path_key;
use tisty_core::api::syncing::mirror::{
    self, Book, Desk, Due, Held, Here, Place, Stood, Unread, Ways, Why, due,
};
use tisty_core::event::Whose;
use tisty_core::model::{DocId, FolderId, Kept};
use tisty_plugin::bridge::holds;
use tisty_plugin::record::Installed;

use super::bringing::brought;
use crate::plugin_next::mirror::{folder_seen, needs, reached};
use crate::session::{Aside, Reads};
use crate::viewing::Stirred;
use crate::{Session, held};

const TURN: &str = "round.lock";
pub const BOOK: &str = "book.json";
const OUT: &str = "mirror.out";
pub const BACK: &str = "mirror.in";

/// What a permission is asked over.
#[derive(Clone, Copy)]
pub enum Over<'a> {
    Nothing,
    Doc(&'a Kept),
    Folder(FolderId),
}

/// Whether a plugin has that permission, over a document or a folder, or at all.
pub type May<'a> = &'a dyn Fn(&State, &Installed, Over<'_>, &str) -> bool;

/// Why one file of a place may not go these ways, by where it ends up.
pub type Lets<'a> = &'a dyn Fn(&Installed, &str, &Path, Ways) -> Result<(), Why>;

/// What a round asks of the app, each time anew: any of it may have changed since the last look.
pub struct Ground<'a> {
    pub session: &'a Mutex<Session>,
    pub machine: &'a str,
    /// What has to be in order on this computer before anything moves, such as the notes of an earlier Tisty.
    pub before: &'a dyn Fn(&Aside, &Path) -> Result<(), Unready>,
    /// The plugin as the person has it now, or nothing when it is off, paused, withdrawn or gone.
    pub standing: &'a dyn Fn(&Whose) -> Option<Installed>,
    pub may: May<'a>,
    /// The folder a place of it is here, once it may do there all that these ways take.
    pub places: &'a dyn Fn(&Installed, &str, Ways) -> Result<Place, Why>,
    pub lets: Lets<'a>,
    /// Told of each document that took words from outside, for whoever has it open.
    pub wrote: &'a dyn Fn(Stirred),
}

/// Something that goes before the round could not be done, so none runs.
#[derive(Debug, PartialEq, Eq)]
pub struct Unready;

/// Why nothing at all moves on this computer, until it is mended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Stuck {
    /// What the person paused or said no to cannot be read, so it is not guessed.
    Unread,
    /// A later Tisty wrote it.
    Newer,
    Before,
}

impl Stuck {
    pub fn word(self) -> &'static str {
        match self {
            Self::Unread => "unread",
            Self::Newer => "newer",
            Self::Before => "before",
        }
    }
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
    print: String,
    /// The folder it chooses from.
    folder: Option<FolderId>,
}

type Owners = BTreeMap<String, Owner>;

fn owners(state: &State) -> Owners {
    let set = state.mirrors().filter_map(|one| {
        let owner = Owner {
            whose: one.whose.clone(),
            print: one.print(),
            folder: one.union.as_ref()?.of.folder,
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
pub fn may(state: &State, record: &Installed, over: Over<'_>, permission: &str) -> bool {
    match over {
        Over::Doc(kept) => reached(state, record, kept, permission),
        Over::Folder(id) => folder_seen(state, record, id, permission),
        Over::Nothing => holds(record, permission),
    }
}

impl Ground<'_> {
    /// Whether it may go all of these ways.
    fn let_in(&self, state: &State, record: &Installed, ways: Ways) -> Result<(), Why> {
        let may = |goes: bool, permission: &str| {
            !goes || (self.may)(state, record, Over::Nothing, permission)
        };
        match may(ways.out, OUT) && may(ways.back, BACK) {
            true => Ok(()),
            false => Err(Why::Unagreed),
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
    // What was cut halfway goes back first, with no other round to write the book meanwhile. A file that cannot yet is
    // for nobody to write, nor to take for what both sides say.
    let halfway = mirror::mended(&home, ground.machine);
    if halfway.stuck.is_some() && halfway.waits.is_empty() {
        return Ran::Stuck(Stuck::Unread);
    }
    if (ground.before)(&seen, &home).is_err() {
        return Ran::Stuck(Stuck::Before);
    }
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
    let docs = seen.paths().docs();
    let mut laid = due(
        &Here {
            state: seen.state(),
            root: &docs,
            cache: None,
            computer: seen.device(),
            reaches: &|whose, kept, ways| {
                of(whose).is_some_and(|one| {
                    needs(ways).all(|all| (ground.may)(seen.state(), one, Over::Doc(kept), all))
                })
            },
            sees: &|whose, folder, ways| {
                of(whose).is_some_and(|one| {
                    let over = Over::Folder(folder);
                    needs(ways).all(|all| (ground.may)(seen.state(), one, over, all))
                })
            },
            places: &|whose, place, ways| {
                let record = of(whose).ok_or(Why::Paused)?;
                ground.let_in(seen.state(), record, ways)?;
                (ground.places)(record, place, ways)
            },
            lets: &|whose, place, at, ways| {
                let record = of(whose).ok_or(Why::Paused)?;
                (ground.lets)(record, place, at, ways)
            },
            runs: &crate::plugin_next::mirror::here::runs,
        },
        &book,
    );
    let still = halfway.waits.iter().map(|at| path_key(at)).collect();
    laid.stand_still(&still, &book);
    let things: Vec<_> = laid.due.iter().map(Due::thing).collect();
    let roots = things
        .iter()
        .map(|one| (one.from.to_owned(), one.root.to_owned()))
        .collect();
    let ways = things
        .iter()
        .map(|one| {
            (
                (one.from.to_owned(), one.doc.to_owned(), one.at.clone()),
                one.ways,
            )
        })
        .collect();
    let mut table = Table {
        ground,
        owners: &owners,
        roots,
        ways,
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
    /// Which ways each document could go with its file when the round began. One that lost any since waits for the next.
    ways: BTreeMap<(String, String, PathBuf), Ways>,
    /// The mirror and place last let go on, and the file: the words that come right after are through it.
    last: Option<(String, PathBuf)>,
}

impl Table<'_> {
    /// One that is not among them was left behind, and it is only taken away.
    fn ways(&self, from: &str, doc: &str, at: &Path) -> Ways {
        let named = (from.to_owned(), doc.to_owned(), at.to_owned());
        let known = self.ways.get(&named);
        known.copied().unwrap_or(Ways {
            out: true,
            back: false,
        })
    }

    fn record(&self, from: &str, at: &Path, ways: Ways) -> Result<Installed, Why> {
        let (name, owner, place) = owner_of(self.owners, from).ok_or(Why::Unread)?;
        let record = (self.ground.standing)(&owner.whose).ok_or(Why::Paused)?;
        let now = (self.ground.places)(&record, place, ways)?;
        if self.roots.get(from) != Some(&now.root) {
            return Err(Why::Moved);
        }
        (self.ground.lets)(&record, place, at, ways)?;
        // Another Tisty may have written since, and what it cannot read now it goes by as it was.
        let _ = crate::session::caught_up(self.ground.session);
        let state = held(self.ground.session).state.clone();
        self.ground.let_in(&state, &record, ways)?;
        let sees = |id| {
            let may = |all| (self.ground.may)(&state, &record, Over::Folder(id), all);
            needs(ways).all(may)
        };
        if !owner.folder.is_none_or(sees) {
            return Err(Why::Moving);
        }
        let still = (state.mirrors()).any(|one| one.name() == *name && one.print() == owner.print);
        match still {
            true => Ok(record),
            false => Err(Why::Unagreed),
        }
    }
}

impl Desk for Table<'_> {
    fn stands(&mut self, from: &str, doc: &str, at: &Path) -> Result<(), Why> {
        self.last = None;
        let ways = self.ways(from, doc, at);
        let record = self.record(from, at, ways)?;
        let state = held(self.ground.session).state.clone();
        let kept = (doc.parse::<DocId>().ok()).and_then(|id| state.docs.get(&id));
        let may = |kept, all| (self.ground.may)(&state, &record, Over::Doc(kept), all);
        let still = |kept| !state.held_away(kept) && needs(ways).all(|all| may(kept, all));
        if !kept.is_some_and(still) {
            return Err(Why::Moving);
        }
        self.last = Some((from.to_owned(), at.to_owned()));
        Ok(())
    }

    fn bring(&mut self, doc: &str, was: &str, words: &str) -> Result<(), Why> {
        let (from, at) = self.last.take().ok_or(Why::Failed)?;
        let record = self.record(&from, &at, self.ways(&from, doc, &at))?;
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
