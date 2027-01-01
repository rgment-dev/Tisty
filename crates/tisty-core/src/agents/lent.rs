//! What the person let out on this computer since Agents went over, told to the round that still writes inside its Linux
//! distributions. It is told and never kept: the old book gets no permission.

use super::carried::{FOR_ALL, links};
use super::gate::{Asked, Gate, gate_holding};
use super::{Ledger, holding};
use crate::event::Whose;
use crate::mirror::{Book, Pause, named};

/// The gate of a distribution: what it holds is its own, and what may reach it is what goes out here by either book.
pub fn gate_of_distro(asked: &Asked<'_>, holds: &Ledger, whose: &Whose, book: &Book) -> Gate {
    if !asked.ledger.went_over() {
        return gate_holding(asked, holds);
    }
    let mut lent = asked.ledger.clone();
    let agreed: Vec<(&str, String)> = (asked.state.mirrors())
        .filter(|one| one.whose == whose && book.granted(&one.name(), &one.print()).is_some())
        .map(|one| (one.key, one.name()))
        .collect();
    let places = links().mirrors.into_iter().flat_map(|(key, link)| {
        let mirror = named(whose, &key);
        (link.to.into_iter()).map(move |to| (mirror.clone(), to.place))
    });
    let places: Vec<(String, String)> = places.collect();
    let alone = said_of_more_than_here(book, places.iter().map(|(mirror, _)| mirror.as_str()));
    let ours = holding(asked.state);
    for kept in asked.state.docs.values().filter(|one| ours(one)) {
        let doc = kept.id.to_string();
        let paused = places.iter().any(|(mirror, place)| {
            let aside =
                |(one, by_person): (&Pause, bool)| !by_person && one.doc == Some(doc.clone());
            let taken_out = asked.ledger.left(&kept.file) && book.pauses_of(mirror).any(aside);
            taken_out || alone.paused(mirror, &doc, place)
        });
        if paused {
            lent.lend(&kept.file, false);
            continue;
        }
        let been: Vec<&str> = (agreed.iter())
            .filter(|(_, mirror)| book.been(mirror, &doc))
            .map(|(key, _)| *key)
            .collect();
        if been.is_empty() {
            continue;
        }
        lent.lend(&kept.file, true);
        if been.contains(&FOR_ALL) {
            lent.take_rule(&kept.file, true);
        }
        // Words another computer approved for this one are let in one by one: only those that went out here.
        let went =
            (book.rows()).any(|row| row.doc == doc && Some(&row.words) == kept.agreed.as_ref());
        if let Some(agreed) = kept.agreed.as_deref().filter(|_| went) {
            lent.let_in(&kept.file, agreed);
        }
    }
    let ledger = &lent;
    gate_holding(&Asked { ledger, ..*asked }, holds)
}

/// An assistant turned off here, or whose own file was left alone here, says nothing of the distribution, which has its own.
fn said_of_more_than_here<'a>(book: &Book, mirrors: impl Iterator<Item = &'a str>) -> Book {
    let mut left = book.clone();
    for (one, by_person) in mirrors.flat_map(|one| book.pauses_of(one)) {
        let of_a_place = one.place.is_some();
        match by_person {
            true if of_a_place && one.doc.is_none() => left.pause(one.clone(), false),
            false if of_a_place || one.doc.is_none() => left.pause_aside(one.clone(), false),
            _ => {}
        }
    }
    left
}

#[cfg(test)]
#[path = "lent_test.rs"]
mod tests;
