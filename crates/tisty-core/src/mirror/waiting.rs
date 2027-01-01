//! What waits for the person's yes and nothing else, whole and with every reason it waits for: one yes lets all of them go.

use std::ops::Range;

use super::round::{agreed, as_it_comes, covered, looked};
use super::{Act, Book, Drift, Foreseen, Side, Thing, Why, weigh};
use super::{came, parted};
use crate::linked::printed;
use crate::pieces;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waiting {
    /// Which side a yes keeps: what goes out is of the document, and what comes in of the file.
    pub keep: Side,
    /// What is there now, or nothing where there is no file yet.
    pub was: Option<Vec<u8>>,
    pub will: Vec<u8>,
    /// The lines of `will` a program would run as it reads it, counted from the first.
    pub runs: Vec<Range<usize>>,
    /// All it waits for, since the one that is told is only the first of them.
    pub whys: Vec<Why>,
}

/// Whether a yes to what it says is all it lacks.
pub fn waits(seen: &Foreseen) -> bool {
    let for_a_yes = matches!(
        seen.act,
        Act::Wait(Why::Others | Why::Elsewhere | Why::First | Why::Runs | Why::Asks | Why::Alike)
    );
    for_a_yes && seen.here.is_some()
}

/// All of it, or nothing when either side is no longer as it was `seen`.
pub fn waiting(book: &Book, one: &Thing, seen: &Foreseen) -> Option<Waiting> {
    let now = looked(one).ok()?;
    if let Some(piece) = one.part {
        let whole = parted::whole(book, one, piece, now)?;
        let same = (&whole.here, &whole.there) == (seen.here.as_ref()?, &seen.there);
        let runs = !whole.runs.is_empty();
        return same.then(|| Waiting {
            keep: Side::Doc,
            was: whole.was.map(String::into_bytes),
            will: whole.will.into_bytes(),
            runs: whole.runs,
            whys: whys(one, runs),
        });
    }
    if let Some(comes) = one.comes {
        return came::waiting(one, comes, &now?, seen);
    }
    let (base, finish) = agreed(book, one, now.as_deref());
    let will = one.form.written(one.words, finish).ok()?;
    let here = printed(&will);
    if Some(&here) != seen.here.as_ref() || now.as_deref().map(printed) != seen.there {
        return None;
    }
    if let Drift::File { now } = weigh(base.as_ref(), &here, now.clone()) {
        // What cannot come in is shown as it is, and who asks whether it would says why not.
        let comes = one.form.brought(one.words, &as_it_comes(book, one, &now));
        let comes = comes.map(|(words, _)| crate::docs::settled(&words).into_bytes());
        return Some(Waiting {
            keep: Side::File,
            was: Some(one.words.as_bytes().to_vec()),
            will: comes.unwrap_or(now),
            runs: Vec::new(),
            whys: vec![Why::Asks],
        });
    }
    let runs = match pieces::does(&one.at, &will) {
        Some(pieces::Does::Runs) => pieces::runs_in(&one.at, &will),
        _ => Vec::new(),
    };
    Some(Waiting {
        keep: Side::Doc,
        was: now,
        whys: whys(one, !runs.is_empty()),
        will,
        runs,
    })
}

fn whys(one: &Thing, runs: bool) -> Vec<Why> {
    let all = [
        (one.others, Why::Others),
        (one.elsewhere, Why::Elsewhere),
        (one.first, Why::First),
        (runs, Why::Runs),
        (one.asks.out, Why::Asks),
    ];
    let all = all.into_iter().filter(|(so, _)| *so);
    all.map(|(_, why)| why).collect()
}

/// What only who writes the file would find, once every word of it is known.
pub(super) fn found_late(book: &Book, one: &Thing) -> Option<Why> {
    if one.part.is_some() {
        return None;
    }
    let now = looked(one).ok()?;
    let (_, finish) = agreed(book, one, now.as_deref());
    let will = one.form.written(one.words, finish).ok()?;
    covered(&will).then_some(Why::Covered)
}

#[cfg(test)]
#[path = "waiting_test.rs"]
mod tests;
