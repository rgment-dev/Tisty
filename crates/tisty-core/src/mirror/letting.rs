//! Files let go of at once. What each would leave is known before the first is touched, and then all of them go or none.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use tisty_platform::{Current, FileIdentity};

use super::batch::{Step, Stopped, held, land_while};
use super::book::{going, one_name};
use super::round::{Stood, as_left, emptied, left, nobody_tells};
use super::{Act, Book, Pause, Row, Unread, Why, parted};
use crate::linked::{Fault, escapes, on_disk, path_key};

/// Whether a file, or a piece of one, may be taken away. Asked only of one that would go, and again right before.
pub type LetsGo<'a> = &'a dyn Fn(&Row) -> Result<(), Why>;

/// Whether what each file would do is still what was agreed, asked before any goes.
pub type Agreed<'a> = &'a dyn Fn(&[Stood]) -> bool;

/// Why nothing was let go of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Halted {
    Unread(Unread),
    /// One that was to go could not, so those before it came back, but for what its `left` says.
    Stopped(Stopped),
    /// What would go or stay is not what was agreed any more.
    Changed,
}

impl From<Unread> for Halted {
    fn from(why: Unread) -> Self {
        Self::Unread(why)
    }
}

/// The same as `let_go` of these, with nothing written nor kept.
pub fn foresee_let_go(
    home: &Path,
    book: &Book,
    what: &[Pause],
    roots: &BTreeMap<String, PathBuf>,
    lets: LetsGo<'_>,
) -> Vec<Stood> {
    let (mut book, held) = (book.clone(), held(home));
    book.resumed(&held);
    let known = book.clone();
    let mut told = Going::of(book, held).over(letting(&known, what, roots), lets);
    told.extend(cut_short(&known, what));
    told
}

/// Those a write cut before left unknown, which nobody can read yet: they stay.
fn cut_short(book: &Book, what: &[Pause]) -> Vec<Stood> {
    book.untold()
        .filter(|row| what.iter().any(|one| one.holds(&row.from, &row.doc)))
        .map(|row| left(row, Act::Wait(Why::Moving)))
        .collect()
}

/// Stops what the person let go of here, and takes away the files it left, those of before too: all that may go, or
/// none. One somebody changed since stays, and so does one whose folder, which `roots` gives by what `signed` says, is
/// not here. What does not go there any more, its `bool` says, is not stopped: it would not come back if one day it did.
/// `lets` says whether a file may be taken away.
pub fn let_go(
    home: &Path,
    here: &str,
    parts: &[(Pause, bool)],
    roots: &BTreeMap<String, PathBuf>,
    lets: LetsGo<'_>,
) -> Result<Vec<Stood>, Halted> {
    let_go_agreed(home, here, parts, roots, lets, &|_| true)
}

/// The same, and nothing goes nor stops when `agreed` says no to what would come of it.
pub fn let_go_agreed(
    home: &Path,
    here: &str,
    parts: &[(Pause, bool)],
    roots: &BTreeMap<String, PathBuf>,
    lets: LetsGo<'_>,
    agreed: Agreed<'_>,
) -> Result<Vec<Stood>, Halted> {
    if parts.is_empty() {
        return Ok(Vec::new());
    }
    let _going = going(home, here)?;
    // Stopped first: cut halfway, nothing writes again what was just taken away.
    let (mut known, stopped) = Book::change(home, here, |book| {
        let stopped = stops(book, parts);
        (book.clone(), stopped)
    })?;
    known.taken_up(home);
    let what: Vec<Pause> = parts.iter().map(|(one, _)| one.clone()).collect();
    let listed = known.clone();
    let mut going = Going::of(known.clone(), held(home));
    let mut told = going.over(letting(&listed, &what, roots), lets);
    told.extend(cut_short(&listed, &what));
    let landed = match agreed(&told) {
        true => going.lands(home, &mut known, lets),
        false => Err(Halted::Changed),
    };
    if let Err(why) = landed {
        // With a file that is not back yet, what it was is for the next one who goes through them to say.
        if !matches!(&why, Halted::Stopped(one) if one.left) {
            known.taken_up(home);
            Book::change(home, here, |book| {
                for one in stopped {
                    book.pause_aside(one, false);
                }
            })?;
        }
        return Err(why);
    }
    if going.book != known {
        going.book.settle(home, &known).map_err(unkept)?;
    }
    Ok(told)
}

fn unkept(why: Fault) -> Unread {
    Unread::Io(why.to_string())
}

/// Those that did not stand still already.
fn stops(book: &mut Book, parts: &[(Pause, bool)]) -> Vec<Pause> {
    let mut new = Vec::new();
    for (one, _) in parts.iter().filter(|(_, goes)| *goes) {
        let had = (book.pauses_of(&one.mirror)).any(|(had, theirs)| !theirs && had == one);
        if !had {
            book.pause_aside(one.clone(), true);
            new.push(one.clone());
        }
    }
    new
}

/// One file to let go of, as its folder is before any of them goes.
struct Letting<'a> {
    row: &'a Row,
    root: Option<&'a Path>,
    /// How many files the folder had, once none is left.
    gone: usize,
    there: bool,
}

fn letting<'a>(
    book: &'a Book,
    what: &[Pause],
    roots: &'a BTreeMap<String, PathBuf>,
) -> Vec<Letting<'a>> {
    let gone: BTreeMap<&Path, usize> = roots
        .values()
        .map(|root| (root.as_path(), emptied(book, root)))
        .collect();
    let mut told = BTreeSet::new();
    what.iter()
        .flat_map(|one| {
            book.rows()
                .filter(|row| !row.only_in() && one.holds(&row.from, &row.doc))
        })
        .filter(|row| told.insert(row.spot().key()))
        .map(|row| {
            let root = roots.get(&row.from).map(PathBuf::as_path);
            Letting {
                row,
                root: root.filter(|root| root.is_dir() && row.at.starts_with(root)),
                gone: root.map_or(0, |root| gone[root]),
                there: row.at.exists(),
            }
        })
        .collect()
}

impl<'a> Letting<'a> {
    /// The folder it is in, once it is there to be looked at.
    fn root(&self) -> Result<&'a Path, Why> {
        match (self.root, self.gone) {
            // The only file it had: thrown away, or on a disk that is not here.
            (Some(_), 1) => Err(Why::Gone),
            // It was there a moment ago: forgotten now, nobody would keep it once its disk is back.
            (Some(_), 0) if self.there && !self.row.at.exists() => Err(Why::NoPlace),
            (Some(root), 0) => Ok(root),
            _ => Err(Why::NoPlace),
        }
    }
}

/// A file that goes, or that loses some of its pieces.
struct Goes<'a> {
    root: &'a Path,
    at: &'a Path,
    seen: String,
    rows: Vec<&'a Row>,
}

impl Goes<'_> {
    fn whole(&self) -> bool {
        self.rows.iter().any(|row| row.part.is_none())
    }
}

struct Going<'a> {
    /// What it says once they are gone.
    book: Book,
    ahead: parted::Ahead,
    files: BTreeMap<String, Goes<'a>>,
    /// Which of `files` goes by each name some disk may take for another.
    names: BTreeMap<String, String>,
    /// Those an earlier turn has yet to put back.
    held: BTreeSet<String>,
}

impl<'a> Going<'a> {
    fn of(book: Book, held: BTreeSet<String>) -> Self {
        Self {
            book,
            ahead: parted::Ahead::default(),
            files: BTreeMap::new(),
            names: BTreeMap::new(),
            held,
        }
    }

    /// A piece that keeps another from opening its file goes once that one is gone, so those are gone over again.
    fn over(&mut self, mut all: Vec<Letting<'a>>, lets: LetsGo<'_>) -> Vec<Stood> {
        let mut told = Vec::new();
        loop {
            let many = all.len();
            let mut waits = Vec::new();
            all.retain(|one| {
                let act = match self.goes(one, lets) {
                    Ok(true) => Act::Leave,
                    Ok(false) => return false,
                    Err(why) => Act::Wait(why),
                };
                let again = act == Act::Wait(Why::Runs);
                let into = if again { &mut waits } else { &mut told };
                into.push(left(one.row, act));
                again
            });
            if all.len() == many || all.is_empty() {
                told.extend(waits);
                return told;
            }
        }
    }

    /// Whether there was one to take.
    fn goes(&mut self, one: &Letting<'a>, lets: LetsGo<'_>) -> Result<bool, Why> {
        let (row, root) = (one.row, one.root()?);
        let at = row.at.as_path();
        let own = path_key(at);
        if self.held.contains(&own) {
            return Err(Why::Moving);
        }
        let key = self.known_as(at)?.unwrap_or_else(|| own.clone());
        if self.files.get(&key).is_some_and(Goes::whole) {
            self.book.forget(row.spot());
            return Ok(false);
        }
        let seen = match row.part {
            // Its text is told by the other name, so it goes the next time.
            Some(_) if key != own => return Err(Why::Moving),
            Some(_) => parted::leaves(&mut self.ahead, &mut self.book, root, row, lets)?,
            None if escapes(root, at) => return Err(Why::Linked),
            None => {
                let print = as_left(&self.book, at)?;
                if print.is_some() {
                    lets(row)?;
                }
                self.book.forget(at);
                print
            }
        };
        let Some(seen) = seen else { return Ok(false) };
        self.names
            .entry(one_name(at))
            .or_insert_with(|| key.clone());
        let file = self.files.entry(key).or_insert_with(|| Goes {
            root,
            at,
            seen,
            rows: Vec::new(),
        });
        file.rows.push(row);
        Ok(true)
    }

    /// The name by which a file is going already. Two names a disk takes for one, as an accent written in two ways, are
    /// the same file. Where the disk cannot tell, the second waits until the first is gone.
    fn known_as(&self, at: &Path) -> Result<Option<String>, Why> {
        let own = path_key(at);
        if self.files.contains_key(&own) {
            return Ok(Some(own));
        }
        let key = self.names.get(&one_name(at));
        let Some((key, one)) = key.and_then(|key| Some((key, self.files.get(key)?))) else {
            return Ok(None);
        };
        match (Current.told_apart(one.at), Current.told_apart(at)) {
            (None, None) => Err(Why::Moving),
            (one, other) => Ok((one == other).then(|| key.clone())),
        }
    }

    /// Takes them all. `known` is what the book on the disk says, where each piece that leaves is noted first.
    fn lands(&mut self, home: &Path, known: &mut Book, lets: LetsGo<'_>) -> Result<(), Halted> {
        let mut steps = Vec::with_capacity(self.files.len());
        for file in self.files.values() {
            let will = match file.whole() {
                true => None,
                false => without(home, (known, &mut self.book), &self.ahead, file)?,
            };
            steps.push(Step {
                root: file.root.to_path_buf(),
                at: file.at.to_path_buf(),
                seen: Some(file.seen.clone()),
                will: will.map(String::into_bytes),
            });
        }
        let files: Vec<&Goes> = self.files.values().collect();
        // Not given any more, it is not what the person said yes to.
        let still = |n: usize| {
            let mut rows = files[n].rows.iter();
            rows.try_for_each(|row| lets(row))
                .map_err(|_| Fault::Changed)
        };
        land_while(home, &steps, &still).map_err(Halted::Stopped)?;
        for one in steps.iter().filter(|one| one.will.is_none()) {
            nobody_tells(home, &one.at);
        }
        Ok(())
    }
}

/// What a file says without its pieces that go, noted on the disk before it is written; `None` when it goes too.
fn without(
    home: &Path,
    (known, next): (&mut Book, &mut Book),
    ahead: &parted::Ahead,
    file: &Goes,
) -> Result<Option<String>, Unread> {
    let (Some(first), Some(now)) = (file.rows.first(), ahead.text(file.at)) else {
        return Err(Unread::Io("nobody can tell what stays in it".into()));
    };
    // One that another took over leaves no text of its own, and the book has to know that it went with it.
    let goes: BTreeSet<String> = file.rows.iter().map(|row| row.spot().key()).collect();
    let also = known
        .beside(first)
        .filter(|row| next.row(row.spot()).is_none())
        .filter(|row| parted::ours(row) || goes.contains(&row.spot().key()))
        .map(|row| row.spot().key())
        .collect();
    let keys = (first.spot().key(), also);
    let last = !next.beside(first).any(parted::ours);
    let print = (file.at, file.seen.as_str());
    let (will, begun) = parted::ending(home, known, print, keys, now, last);
    let text = on_disk(file.at).map_err(unkept)?.unwrap_or_default();
    known
        .begin(home, begun.clone(), &String::from_utf8_lossy(&text))
        .map_err(unkept)?;
    next.done(begun);
    Ok(will)
}

#[cfg(test)]
#[path = "letting_test.rs"]
mod tests;
