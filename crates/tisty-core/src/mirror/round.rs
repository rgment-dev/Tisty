//! One look at every document and its file, doing what each needs and saying what waits.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use super::book::{going, one_name};
use super::form::{blank, found, markdown};
use super::parted;
use super::{
    Act, Answer, Book, Case, Drift, Endings, Finish, Form, Pause, Row, Spot, Unread, Ways, Why,
    decide, weigh,
};
use crate::linked::{self, Fault, escapes, on_disk, path_key, printed, write_over};
use crate::pieces::Piece;

/// One document with the file it goes to.
#[derive(Debug, Clone)]
pub struct Thing<'a> {
    /// Who keeps it so, by the name its words are signed with.
    pub from: &'a str,
    pub doc: &'a str,
    pub words: &'a str,
    pub root: &'a Path,
    pub at: PathBuf,
    pub form: &'a Form,
    pub ways: Ways,
    pub asks: Ways,
    pub others: bool,
    pub elsewhere: bool,
    pub first: bool,
    pub paused: bool,
    /// Another file of this document in this place could not even be looked at.
    pub partly: bool,
    /// What the file is like when there is none yet.
    pub born: Finish,
    /// Whatever the file is like, what goes to it ends its lines with `\n` and has no byte order mark.
    pub plain: bool,
    /// Only this piece of the file, whose rest stays as it is. It only goes out.
    pub part: Option<&'a Piece>,
}

impl Thing<'_> {
    pub fn spot(&self) -> Spot<'_> {
        Spot::of(&self.at, self.part, self.doc)
    }

    /// Nothing of the person's holds it.
    pub(super) fn free(&self) -> bool {
        !(self.paused || self.others || self.elsewhere || self.first)
    }
}

/// Who writes the words that come back into the document.
pub trait Desk {
    /// `words` come from outside, so they pass what any such write does: they may not make the document one of another
    /// kind, which is `Barred`. One that no longer reads as `was` is left alone, and is `Moving`.
    fn bring(&mut self, doc: &str, was: &str, words: &str) -> Result<(), Why>;

    /// Asked right before each write and each word brought: what let it be may have been taken back since it was laid.
    fn stands(&mut self, _from: &str, _doc: &str) -> Result<(), Why> {
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stood {
    pub doc: String,
    pub at: PathBuf,
    pub part: Option<Piece>,
    /// What was done; a wait says why.
    pub act: Act,
}

/// One for each thing, in their order, and after them one for each file left behind. What the person said has to be on
/// the disk by then, with `Book::change`: what they say while it goes on is heard before each write.
pub fn round(home: &Path, book: &mut Book, things: &[Thing], desk: &mut impl Desk) -> Vec<Stood> {
    let Ok(_going) = going(home) else {
        let waits = |one: &Thing| Stood {
            doc: one.doc.to_string(),
            at: one.at.clone(),
            part: one.part.cloned(),
            act: Act::Wait(Why::Moving),
        };
        return things.iter().map(waits).collect();
    };
    let mut to: BTreeMap<String, usize> = BTreeMap::new();
    for one in things {
        *to.entry(one.spot().name()).or_default() += 1;
    }
    let before = book.clone();
    book.taken_up(home);
    let roots: BTreeSet<&Path> = things.iter().map(|one| one.root).collect();
    let emptied: BTreeMap<&Path, usize> = roots
        .into_iter()
        .map(|root| (root, emptied(book, root)))
        .collect();
    let free: BTreeMap<String, Free> = to
        .iter()
        .filter(|(_, many)| **many > 1)
        .map(|(at, _)| (at.clone(), free(book, things, at)))
        .collect();
    let crowded = parted::crowded(book, things);
    let mut round = Round {
        home,
        was: &before,
        desk,
    };
    let mut taken = BTreeSet::new();
    let mut told: Vec<Stood> = things
        .iter()
        .enumerate()
        .map(|(nth, one)| {
            let at = one.spot().name();
            // It may come twice too, from two unions, and only the first of them writes.
            let other = match free.get(&at) {
                Some(Free::To(doc, from)) => {
                    *doc != one.doc
                        || from.is_some_and(|from| from != one.from)
                        || !taken.insert(at)
                }
                Some(Free::Nobody) => true,
                None => false,
            };
            let act = match other || crowded.contains(&nth) {
                true => Act::Wait(Why::Two),
                false => stood(&mut round, book, one, emptied[one.root]),
            };
            Stood {
                doc: one.doc.to_string(),
                at: one.at.clone(),
                part: one.part.cloned(),
                act,
            }
        })
        .collect();
    let left = left_behind(&mut round, book, things, &told);
    told.extend(left);
    // Lost, it costs nothing: both sides already say the same, and the next round notes it.
    if *book != before && book.settle(home, &before).is_err() {
        crate::witness::warn(
            crate::witness::channel::STORE,
            "mirrored files were written but the book could not be kept",
            &[],
        );
    }
    told
}

enum Free<'a> {
    /// The document that may go to a file several name, and the one of its unions that takes it there.
    To(&'a str, Option<&'a str>),
    Nobody,
}

/// The one the person chose, or the only one that would write: one that waits for them, or is paused, takes the file
/// from nobody.
fn free<'a>(book: &Book, things: &[Thing<'a>], at: &str) -> Free<'a> {
    let all: Vec<&Thing<'a>> = things
        .iter()
        .filter(|one| one.spot().name() == at)
        .collect();
    let goes = |one: &&&Thing<'a>| {
        // Kept by a union that takes it there no more, the file is still its document's.
        let theirs = |row: &Row| {
            let mut others = all.iter();
            row.from != one.from && others.any(|it| it.doc == row.doc && it.from == row.from)
        };
        let mine = |row: &Row| row.doc == one.doc && !theirs(row);
        book.row(one.spot()).is_some_and(mine) || one.free()
    };
    let going: Vec<&&Thing<'a>> = all.iter().filter(goes).collect();
    let docs = going.iter().map(|one| one.doc);
    let chosen = all.first().and_then(|one| book.chosen(one.spot(), docs));
    let chosen = chosen.and_then(|doc| all.iter().find(|one| one.doc == doc));
    match (chosen, going.as_slice()) {
        (Some(one), _) => Free::To(one.doc, None),
        (None, [one]) => Free::To(one.doc, Some(one.from)),
        _ => Free::Nobody,
    }
}

pub(super) struct Round<'a, D> {
    pub(super) home: &'a Path,
    was: &'a Book,
    desk: &'a mut D,
}

impl<D: Desk> Round<'_, D> {
    pub(super) fn stands(&mut self, one: &Thing) -> Result<(), Why> {
        let now = Book::open(self.home, self.was.here()).map_err(|_| Why::Failed)?;
        match now.stopped(self.was, one.from, one.doc, one.spot()) {
            Some(why) => Err(why),
            None => self.desk.stands(one.from, one.doc),
        }
    }

    /// The last look before a file is written, once every word it takes is known.
    fn put(&mut self, one: &Thing, file: &[u8], seen: &Option<String>) -> Result<(), Why> {
        if covered(file) {
            return Err(Why::Covered);
        }
        self.stands(one)?;
        self.lands(one, file, seen, &printed(file))
    }

    /// `here` is the print of what the document leaves there.
    pub(super) fn lands(
        &mut self,
        one: &Thing,
        file: &[u8],
        seen: &Option<String>,
        here: &str,
    ) -> Result<(), Why> {
        // The disk may have gone since the round began, and a new file is what would not notice.
        if !one.root.is_dir() {
            return Err(Why::NoPlace);
        }
        if seen.is_none() && away(self.was, one, emptied(self.was, one.root), here) {
            return Err(Why::NoPlace);
        }
        if escapes(one.root, &one.at) {
            return Err(Why::Linked);
        }
        write_over(self.home, &one.at, file, Some(seen)).map_err(|why| said(&why))
    }
}

pub(super) fn covered(file: &[u8]) -> bool {
    std::str::from_utf8(file).is_ok_and(crate::veiled::holds_a_mark)
}

/// Whether the folder lost all it had, `emptied` files, with no yes to make it anew with these very words.
pub(super) fn away(book: &Book, one: &Thing, emptied: usize, print: &str) -> bool {
    // The only file of a folder can be thrown away by itself; one never written has nothing to say that it is here.
    let alone = usize::from(book.row(one.spot()).is_some());
    let anew = |said: &Answer| said.anew && said.here == print;
    emptied > alone && !book.answered(one.spot()).is_some_and(anew)
}

fn stood<D: Desk>(round: &mut Round<'_, D>, book: &mut Book, one: &Thing, emptied: usize) -> Act {
    let home = round.home;
    if one.paused {
        return Act::Wait(Why::Paused);
    }
    if !one.root.is_dir() {
        return Act::Wait(Why::NoPlace);
    }
    if escapes(one.root, &one.at) {
        return Act::Wait(Why::Linked);
    }
    if crate::holes::a_hole(&one.at) {
        return Act::Wait(Why::Away);
    }
    let now = match on_disk(&one.at) {
        Ok(now) => now,
        Err(why) => return Act::Wait(said(&why)),
    };
    if let Some(piece) = one.part {
        return parted::stood(round, book, one, piece, now, emptied);
    }
    let seen = now.as_deref().map(printed);
    // Written from another document, the file is only what Tisty left there while nobody touched it since.
    let base = book
        .row(&one.at)
        .filter(|row| row.doc == one.doc || seen.as_ref() == Some(&row.file));
    let finish = match (base, &now) {
        (Some(row), _) => row.finish,
        (None, Some(now)) => found(one.form, now),
        (None, None) => one.born,
    };
    let finish = made_plain(one, finish);
    let Ok(here) = one.form.written(one.words, finish) else {
        return Act::Wait(Why::Unfit);
    };
    let print = printed(&here);
    if away(book, one, emptied, &print) {
        return Act::Wait(Why::NoPlace);
    }
    let drift = weigh(base, &print, now);
    let case = Case {
        ways: one.ways,
        asks: one.asks,
        others: one.others,
        elsewhere: one.elsewhere,
        first: one.first,
        blank: std::str::from_utf8(&here).is_ok_and(blank),
        seen: seen.as_deref(),
        answer: book.answered(&one.at),
    };
    let act = decide(&drift, &print, &case);
    let done = match act {
        Act::Rest => {
            // Known by its print alone until now, and these are the words both sides agree on.
            if book.row(&one.at).is_some_and(|row| row.words.is_empty()) {
                let _ = noted(home, book, one, &here, finish);
            }
            book.kept_by(&one.at, one.from);
            went(book, one, act);
            return act;
        }
        // The first time is the person's to say, even where only the ends of the lines would change.
        Act::Wait(_) if one.first && one.ways.out => return act,
        Act::Wait(_) if only_finish(one, &drift).is_none() => return act,
        Act::Note => noted(home, book, one, &here, finish),
        Act::Write => write(round, book, one, &here, seen, finish),
        _ => came(round, book, one, &drift, act),
    };
    if done.is_ok() {
        went(book, one, act);
    }
    done.unwrap_or_else(Act::Wait)
}

/// Notes that the document was let out. `act` is what was judged: to end the lines of a file another way is a write too,
/// and nobody said yes to it.
pub(super) fn went(book: &mut Book, one: &Thing, act: Act) {
    let yes = match act {
        Act::Write => true,
        // A first time that came to this was said yes to.
        Act::Rest | Act::Note => one.first || !one.elsewhere,
        // Words that only came in are no yes to let the document out.
        _ => !one.first && !one.elsewhere,
    };
    if one.ways.out && yes {
        book.came_by(one.from, one.doc);
    }
}

// A document whose fields or title changed goes to another file. The one it leaves is taken away only once every file
// it has now is in its place, so that it is never nowhere.
fn left_behind<D: Desk>(
    round: &mut Round<'_, D>,
    book: &mut Book,
    things: &[Thing],
    told: &[Stood],
) -> Vec<Stood> {
    let mut now: BTreeMap<(&str, &str), Vec<(&Thing, Act)>> = BTreeMap::new();
    for (one, stood) in things.iter().zip(told) {
        let files = now.entry((one.from, one.doc)).or_default();
        files.push((one, stood.act));
    }
    // The same document may have spelled its file another way before, and some disks keep both.
    let mut keys = BTreeSet::new();
    let mut names: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
    for one in things {
        keys.insert(path_key(&one.at));
        names.entry(one_name(&one.at)).or_default().insert(one.doc);
    }
    let in_use = |row: &Row| match row.part {
        Some(_) => parted::in_use(things, row),
        None => {
            keys.contains(&path_key(&row.at))
                || (names.get(&one_name(&row.at)))
                    .is_some_and(|docs| docs.iter().any(|doc| *doc != row.doc))
        }
    };
    let behind: Vec<(Row, &Thing, Vec<&Path>)> = book
        .rows()
        .filter(|row| !row.from.is_empty() && !in_use(row))
        .filter_map(|row| {
            let files = now.get(&(row.from.as_str(), row.doc.as_str()))?;
            let settled = |(one, act): &(&Thing, Act)| {
                one.ways.out && !one.paused && !one.partly && !matches!(act, Act::Wait(_))
            };
            let (one, _) = files.first()?;
            (files.iter().all(settled) && row.at.starts_with(one.root)).then(|| {
                let at = files.iter().map(|(one, _)| one.at.as_path());
                (row.clone(), *one, at.collect())
            })
        })
        .collect();
    behind
        .into_iter()
        .filter_map(|(row, one, now)| {
            let took = match round.stands(one) {
                Ok(()) => take(round.home, book, one.root, &row, &now),
                Err(why) => Err(why),
            };
            let act = match took {
                Ok(true) => Act::Leave,
                Ok(false) => return None,
                Err(why) => Act::Wait(why),
            };
            Some(left(&row, act))
        })
        .collect()
}

/// Stops what the person let go of here, and takes away the files it left, those of before too. One somebody changed
/// since stays, and so does one whose folder, which `roots` gives by what `signed` says, is not here. What does not go
/// there any more, `goes` says, is not stopped: it would not come back if one day it did.
pub fn let_go(
    home: &Path,
    here: &str,
    what: &Pause,
    goes: bool,
    roots: &BTreeMap<String, PathBuf>,
) -> Result<Vec<Stood>, Unread> {
    let _going = going(home)?;
    // Stopped first: cut halfway, nothing writes again what was just taken away.
    let mut book = Book::change(home, here, |book| {
        if goes {
            book.pause(what.clone(), true);
        }
        book.clone()
    })?;
    let was = book.clone();
    book.taken_up(home);
    let untold = book.untold().filter(|row| what.holds(&row.from, &row.doc));
    let untold: Vec<Stood> = untold
        .map(|row| left(row, Act::Wait(Why::Moving)))
        .collect();
    let told = letting(&book.clone(), what, roots)
        .into_iter()
        .filter_map(|one| one.taken(home, &mut book))
        .chain(untold)
        .collect();
    if book != was {
        let failed = |why: Fault| Unread::Io(why.to_string());
        book.settle(home, &was).map_err(failed)?;
    }
    Ok(told)
}

/// One file to let go of, as its folder was before the first of them went.
struct Letting<'a> {
    row: &'a Row,
    root: Option<&'a Path>,
    /// How many files the folder had, once none is left.
    gone: usize,
    there: bool,
}

fn letting<'a>(
    book: &'a Book,
    what: &Pause,
    roots: &'a BTreeMap<String, PathBuf>,
) -> Vec<Letting<'a>> {
    let gone: BTreeMap<&Path, usize> = roots
        .values()
        .map(|root| (root.as_path(), emptied(book, root)))
        .collect();
    book.rows()
        .filter(|row| what.holds(&row.from, &row.doc))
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

impl Letting<'_> {
    fn taken(&self, home: &Path, book: &mut Book) -> Option<Stood> {
        let at = &self.row.at;
        let took = match (self.root, self.gone) {
            // The only file it had: thrown away, or on a disk that is not here.
            (Some(_), 1) => Err(Why::Gone),
            // It was there a moment ago: forgotten now, nobody would keep it once its disk is back.
            (Some(_), 0) if self.there && !at.exists() => Err(Why::NoPlace),
            (Some(root), 0) => take(home, book, root, self.row, &[]),
            _ => Err(Why::NoPlace),
        };
        let act = match took {
            Ok(true) => Act::Leave,
            Ok(false) => return None,
            Err(why) => Act::Wait(why),
        };
        Some(left(self.row, act))
    }
}

fn left(row: &Row, act: Act) -> Stood {
    Stood {
        doc: row.doc.clone(),
        at: row.at.clone(),
        part: row.part.as_ref().map(|part| part.piece.clone()),
        act,
    }
}

pub(super) struct Unnoted;

impl linked::Book for Unnoted {
    fn written(&self, _: &Path) -> Option<&str> {
        None
    }

    fn settle(&mut self, _: &Path, _: &[u8]) {}

    fn forget(&mut self, _: &Path) {}
}

fn take(home: &Path, book: &mut Book, root: &Path, row: &Row, now: &[&Path]) -> Result<bool, Why> {
    match row.part {
        Some(_) => parted::take_away(home, book, root, row),
        None => take_away(home, book, root, &row.at, now),
    }
}

/// Takes away a file that is as Tisty left it, with a copy kept, and forgets it. Whether there was one to take. `now`
/// are the files its document has.
fn take_away(
    home: &Path,
    book: &mut Book,
    root: &Path,
    at: &Path,
    now: &[&Path],
) -> Result<bool, Why> {
    if crate::holes::a_hole(at) {
        return Err(Why::Away);
    }
    let was = on_disk(at).map_err(|why| said(&why))?;
    let print = was.as_deref().map(printed);
    if print.is_some() && book.row(at).map(|row| &row.file) != print.as_ref() {
        return Err(Why::Behind);
    }
    let there: Result<Vec<_>, Fault> = now.iter().map(|one| on_disk(one)).collect();
    let there = there.map_err(|why| said(&why))?;
    let took = linked::remove(home, &mut Unnoted, root, at, Some(&print));
    let took = took.map_err(|why| match why {
        Fault::Changed => Why::Behind,
        why => said(&why),
    })?;
    // Two names a disk takes for one, as an accent written in two ways, were the same file all along.
    for (one, there) in now.iter().zip(there) {
        if let Some(there) = there.filter(|_| !one.exists()) {
            write_over(home, one, &there, Some(&None)).map_err(|why| said(&why))?;
        }
    }
    book.forget(at);
    Ok(took)
}

// How many files a folder had, once none is left: a disk that is not here, or a folder somebody is moving.
fn emptied(book: &Book, root: &Path) -> usize {
    let all = book.files().filter(|at| at.starts_with(root));
    // Several pieces of one file are one file.
    let all: BTreeMap<String, &Path> = all.map(|at| (path_key(at), at)).collect();
    match all.values().any(|at| at.exists()) {
        true => 0,
        false => all.len(),
    }
}

pub(super) fn said(why: &Fault) -> Why {
    match why {
        Fault::TooBig => Why::TooBig,
        Fault::Linked => Why::Linked,
        Fault::Changed => Why::Moving,
        Fault::NoSuchBackup | Fault::Io(_) => Why::Failed,
    }
}

// Nothing is written where only the way back is on, so there the file is taken as it is.
fn made_plain(one: &Thing, finish: Finish) -> Finish {
    match one.plain && one.ways.out {
        true => Finish {
            endings: Endings::Lf,
            bom: false,
            ..finish
        },
        false => finish,
    }
}

// Saved with other line endings, a file says no new word: whatever way is off, there is nothing to ask.
fn only_finish(one: &Thing, drift: &Drift) -> Option<Finish> {
    let now = match drift {
        Drift::File { now } | Drift::Older { now } => now,
        // Its own endings are not kept where every file is plain, so with the same words it is no stranger.
        Drift::Stranger { now } if one.plain => now,
        _ => return None,
    };
    let (words, finish) = one.form.brought(one.words, now).ok()?;
    (words == crate::docs::settled(one.words)).then_some(finish)
}

// Enough to know a folder that a slow cloud or an old copy took back, and few enough to look through.
const MOST_BEFORE: usize = 8;

/// `covered` is what the file held before Tisty wrote it, when it did, the last one at the end.
fn row(
    book: &Book,
    one: &Thing,
    words: &str,
    file: &[u8],
    finish: Finish,
    covered: impl IntoIterator<Item = String>,
) -> Row {
    let print = printed(file);
    let was = book.row(&one.at).filter(|row| row.doc == one.doc);
    let mut before: Vec<String> = was.map(|row| row.before.clone()).unwrap_or_default();
    for one in covered {
        before.retain(|was| *was != one);
        before.push(one);
    }
    before.retain(|one| *one != print);
    before.drain(..before.len().saturating_sub(MOST_BEFORE));
    Row {
        at: one.at.clone(),
        doc: one.doc.to_string(),
        from: one.from.to_string(),
        said: print.clone(),
        before,
        file: print,
        words: printed(words.as_bytes()),
        finish,
        part: None,
    }
}

fn noted(
    home: &Path,
    book: &mut Book,
    one: &Thing,
    file: &[u8],
    finish: Finish,
) -> Result<Act, Why> {
    let row = row(book, one, one.words, file, finish, None);
    book.agree(home, row, one.words).map_err(|why| said(&why))?;
    Ok(Act::Note)
}

fn write<D: Desk>(
    round: &mut Round<'_, D>,
    book: &mut Book,
    one: &Thing,
    here: &[u8],
    seen: Option<String>,
    finish: Finish,
) -> Result<Act, Why> {
    round.put(one, here, &seen)?;
    // What Tisty left there too: gone or covered since, a slow cloud may still bring it back.
    let was = book.row(&one.at).filter(|row| row.doc == one.doc);
    let covered = [was.map(|row| row.file.clone()), seen];
    let row = row(
        book,
        one,
        one.words,
        here,
        finish,
        covered.into_iter().flatten(),
    );
    book.agree(round.home, row, one.words)
        .map_err(|why| said(&why))?;
    Ok(Act::Write)
}

fn came<D: Desk>(
    round: &mut Round<'_, D>,
    book: &mut Book,
    one: &Thing,
    drift: &Drift,
    act: Act,
) -> Result<Act, Why> {
    let home = round.home;
    let (Drift::File { now }
    | Drift::Both { now }
    | Drift::Stranger { now }
    | Drift::Older { now }) = drift
    else {
        return Err(Why::Failed);
    };
    let base = book.words(home, &one.at);
    let from = match (act, &base) {
        (Act::Weave, Some(base)) => base.as_str(),
        _ => one.words,
    };
    let (theirs, finish) = one.form.brought(from, now).map_err(|_| Why::Unfit)?;
    if theirs == crate::docs::settled(one.words) {
        let plain = made_plain(one, finish);
        if plain == finish {
            return noted(home, book, one, now, finish);
        }
        // Words that are there already need nobody's yes to end their lines another way.
        let here = one.form.written(one.words, plain).map_err(|_| Why::Unfit)?;
        return write(round, book, one, &here, Some(printed(now)), plain);
    }
    if theirs.len() as u64 > crate::docs::BODY_AT_MOST {
        return Err(Why::TooBig);
    }
    if covered(now) {
        return Err(Why::Covered);
    }
    if crate::agent::secret_in(now).is_some() {
        return Err(Why::Secret);
    }
    let words = match act {
        Act::Weave => {
            // The join goes by paragraphs, and a table of commas or a script is not made of them.
            let base = base
                .as_deref()
                .filter(|_| markdown(&one.at))
                .ok_or(Why::Both)?;
            crate::merge::merged(base, one.words, &theirs).ok_or(Why::Both)?
        }
        _ => theirs,
    };
    let finish = made_plain(one, finish);
    let file = one.form.written(&words, finish).map_err(|_| Why::Unfit)?;
    if covered(&file) {
        return Err(Why::Covered);
    }
    round.stands(one)?;
    round.desk.bring(one.doc, one.words, &words)?;
    let there = printed(now);
    // The document has it already: cut here, the file is what is behind, and the next round sends it.
    if file != *now {
        let brought = row(book, one, &words, now, finish, None);
        book.agree(home, brought, &words)
            .map_err(|why| said(&why))?;
        round.put(one, &file, &Some(there.clone()))?;
    }
    let covered = (file != *now).then_some(there);
    let row = row(book, one, &words, &file, finish, covered);
    book.agree(home, row, &words).map_err(|why| said(&why))?;
    Ok(act)
}

#[cfg(test)]
#[path = "round_test.rs"]
mod tests;
