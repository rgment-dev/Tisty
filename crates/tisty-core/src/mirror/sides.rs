//! What a document and its file say where neither goes over the other, for the person to choose with both in front.

use std::path::Path;

use super::round::{agreed, foresee, looked};
use super::{Act, Answer, Book, Foreseen, Side, Thing, Why};
use crate::linked::printed;
use crate::pieces;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sides {
    /// What the document would leave in the file, whole.
    pub here: Vec<u8>,
    pub there: Vec<u8>,
    /// What the document would say with the words of the file, or nothing when they are not words.
    pub brings: Option<String>,
    /// Another program would run a part of what the document leaves there.
    pub runs: bool,
}

/// Both, or nothing when either is no longer as it was `seen`.
pub fn sides(book: &Book, one: &Thing, seen: &Foreseen) -> Option<Sides> {
    if one.part.is_some() {
        return None;
    }
    let there = looked(one).ok()??;
    let (_, finish) = agreed(book, one, Some(&there));
    let here = one.form.written(one.words, finish).ok()?;
    let same = |words: &[u8], print: &Option<String>| Some(printed(words)) == *print;
    if !same(&here, &seen.here) || !same(&there, &seen.there) {
        return None;
    }
    let brings = one.form.brought(one.words, &there).ok();
    Some(Sides {
        brings: brings.map(|(words, _)| crate::docs::settled(&words)),
        runs: pieces::does(&one.at, &here) == Some(pieces::Does::Runs),
        here,
        there,
    })
}

/// What a round would do once the person said to keep that side of the thing at `nth`, with nothing said nor written.
pub fn would(
    home: &Path,
    book: &Book,
    things: &[Thing],
    (nth, seen): (usize, &Foreseen),
    keep: Side,
) -> Act {
    let Some((one, here)) = things.get(nth).zip(seen.here.clone()) else {
        return Act::Wait(Why::Unread);
    };
    let mut then = book.clone();
    let answer = Answer {
        keep,
        here,
        there: seen.there.clone(),
        anew: false,
    };
    then.answer(one.spot(), answer);
    let told = foresee(home, &then, things);
    told.get(nth).map_or(Act::Wait(Why::Unread), |one| one.act)
}

#[cfg(test)]
#[path = "sides_test.rs"]
mod tests;
