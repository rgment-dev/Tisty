//! One look at every document and its file, doing what each needs and saying what waits.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use super::form::{blank, found, markdown};
use super::{Act, Book, Case, Drift, Endings, Finish, Form, Row, Ways, Why, decide, weigh};
use crate::linked::{self, Fault, escapes, on_disk, path_key, printed, write_over};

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
}

/// Who writes the words that come back into the document.
pub trait Desk {
    /// `words` come from outside, so they pass what any such write does: they may not make the document one of another
    /// kind, which is `Barred`. One that no longer reads as `was` is left alone, and is `Moving`.
    fn bring(&mut self, doc: &str, was: &str, words: &str) -> Result<(), Why>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stood {
    pub doc: String,
    pub at: PathBuf,
    /// What was done; a wait says why.
    pub act: Act,
}

/// One for each thing, in their order, and after them one for each file left behind.
pub fn round(home: &Path, book: &mut Book, things: &[Thing], desk: &mut impl Desk) -> Vec<Stood> {
    let mut to: BTreeMap<String, usize> = BTreeMap::new();
    for one in things {
        *to.entry(path_key(&one.at)).or_default() += 1;
    }
    let before = book.clone();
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
    let mut taken = BTreeSet::new();
    let mut told: Vec<Stood> = things
        .iter()
        .map(|one| {
            let at = path_key(&one.at);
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
            let act = match other {
                true => Act::Wait(Why::Two),
                false => stood(home, book, one, desk, emptied[one.root]),
            };
            Stood {
                doc: one.doc.to_string(),
                at: one.at.clone(),
                act,
            }
        })
        .collect();
    let left = left_behind(home, book, things, &told, &to);
    told.extend(left);
    // Lost, it costs nothing: both sides already say the same, and the next round notes it.
    if *book != before && book.keep(home).is_err() {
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
        .filter(|one| path_key(&one.at) == at)
        .collect();
    let goes = |one: &&&Thing<'a>| {
        let holds = book.row(&one.at).is_some_and(|row| row.doc == one.doc);
        holds || !(one.paused || one.others || one.elsewhere || one.first)
    };
    let going: Vec<&&Thing<'a>> = all.iter().filter(goes).collect();
    let docs = going.iter().map(|one| one.doc);
    let chosen = all
        .iter()
        .find(|one| book.chosen(&one.at, docs.clone()) == Some(one.doc));
    match (chosen, going.as_slice()) {
        (Some(one), _) => Free::To(one.doc, None),
        (None, [one]) => Free::To(one.doc, Some(one.from)),
        _ => Free::Nobody,
    }
}

fn stood(home: &Path, book: &mut Book, one: &Thing, desk: &mut impl Desk, emptied: usize) -> Act {
    if one.paused {
        return Act::Wait(Why::Paused);
    }
    // The only file of a folder can be thrown away by itself; one never written has nothing to say that it is here.
    let away = match book.row(&one.at) {
        Some(_) => emptied > 1 && book.answered(&one.at).is_none(),
        None => emptied > 0,
    };
    if away || !one.root.is_dir() {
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
    let drift = weigh(base, &print, now);
    let case = Case {
        ways: one.ways,
        asks: one.asks,
        others: one.others,
        elsewhere: one.elsewhere,
        first: one.first,
        blank: std::str::from_utf8(&here).is_ok_and(blank),
        answer: book.answered(&one.at),
    };
    let act = decide(&drift, &print, &case);
    let done = match act {
        Act::Rest => {
            // Known by its print alone until now, and these are the words both sides agree on.
            if book.row(&one.at).is_some_and(|row| row.words.is_empty()) {
                let _ = noted(home, book, one, &here, finish);
            }
            book.kept_by(&one.at, one.from, one.doc);
            return act;
        }
        // The first time is the person's to say, even where only the ends of the lines would change.
        Act::Wait(_) if one.first && one.ways.out => return act,
        Act::Wait(_) if only_finish(one, &drift).is_none() => return act,
        Act::Note => noted(home, book, one, &here, finish),
        Act::Write => write(home, book, one, &here, seen, finish),
        _ => came(home, book, one, &drift, act, desk),
    };
    done.unwrap_or_else(Act::Wait)
}

// A document whose fields or title changed goes to another file. The one it leaves is taken away only once every file
// it has now is in its place, so that it is never nowhere.
fn left_behind(
    home: &Path,
    book: &mut Book,
    things: &[Thing],
    told: &[Stood],
    to: &BTreeMap<String, usize>,
) -> Vec<Stood> {
    let mut now: BTreeMap<(&str, &str), Vec<(&Thing, Act)>> = BTreeMap::new();
    for (one, stood) in things.iter().zip(told) {
        let files = now.entry((one.from, one.doc)).or_default();
        files.push((one, stood.act));
    }
    let behind: Vec<(Row, &Path, Vec<&Path>)> = book
        .rows()
        .filter(|row| !row.from.is_empty() && !to.contains_key(&path_key(&row.at)))
        .filter_map(|row| {
            let files = now.get(&(row.from.as_str(), row.doc.as_str()))?;
            let settled = |(one, act): &(&Thing, Act)| {
                one.ways.out && !one.paused && !one.partly && !matches!(act, Act::Wait(_))
            };
            let (one, _) = files.first()?;
            (files.iter().all(settled) && row.at.starts_with(one.root)).then(|| {
                let at = files.iter().map(|(one, _)| one.at.as_path());
                (row.clone(), one.root, at.collect())
            })
        })
        .collect();
    behind
        .into_iter()
        .filter_map(|(row, root, now)| {
            let act = match take_away(home, book, root, &row.at, &now) {
                Ok(true) => Act::Leave,
                Ok(false) => return None,
                Err(why) => Act::Wait(why),
            };
            Some(Stood {
                doc: row.doc,
                at: row.at,
                act,
            })
        })
        .collect()
}

struct Unnoted;

impl linked::Book for Unnoted {
    fn written(&self, _: &Path) -> Option<&str> {
        None
    }

    fn settle(&mut self, _: &Path, _: &[u8]) {}

    fn forget(&mut self, _: &Path) {}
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
    let all: Vec<_> = book.rows().filter(|row| row.at.starts_with(root)).collect();
    match all.iter().any(|row| row.at.exists()) {
        true => 0,
        false => all.len(),
    }
}

fn said(why: &Fault) -> Why {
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

fn row(one: &Thing, words: &str, file: &[u8], finish: Finish, before: Option<String>) -> Row {
    let print = printed(file);
    Row {
        at: one.at.clone(),
        doc: one.doc.to_string(),
        from: one.from.to_string(),
        said: print.clone(),
        before: before.filter(|was| *was != print),
        file: print,
        words: printed(words.as_bytes()),
        finish,
    }
}

fn noted(
    home: &Path,
    book: &mut Book,
    one: &Thing,
    file: &[u8],
    finish: Finish,
) -> Result<Act, Why> {
    let row = row(one, one.words, file, finish, None);
    book.agree(home, row, one.words).map_err(|why| said(&why))?;
    Ok(Act::Note)
}

fn write(
    home: &Path,
    book: &mut Book,
    one: &Thing,
    here: &[u8],
    seen: Option<String>,
    finish: Finish,
) -> Result<Act, Why> {
    write_over(home, &one.at, here, Some(&seen)).map_err(|why| said(&why))?;
    let row = row(one, one.words, here, finish, seen);
    book.agree(home, row, one.words).map_err(|why| said(&why))?;
    Ok(Act::Write)
}

fn came(
    home: &Path,
    book: &mut Book,
    one: &Thing,
    drift: &Drift,
    act: Act,
    desk: &mut impl Desk,
) -> Result<Act, Why> {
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
        return write(home, book, one, &here, Some(printed(now)), plain);
    }
    if theirs.len() as u64 > crate::docs::BODY_AT_MOST {
        return Err(Why::TooBig);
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
    desk.bring(one.doc, one.words, &words)?;
    let there = printed(now);
    // The document has it already: cut here, the file is what is behind, and the next round sends it.
    if file != *now {
        let brought = row(one, &words, now, finish, None);
        book.agree(home, brought, &words)
            .map_err(|why| said(&why))?;
        write_over(home, &one.at, &file, Some(&Some(there.clone()))).map_err(|why| said(&why))?;
    }
    let row = row(one, &words, &file, finish, Some(there));
    book.agree(home, row, &words).map_err(|why| said(&why))?;
    Ok(act)
}

#[cfg(test)]
#[path = "round_test.rs"]
mod tests;
