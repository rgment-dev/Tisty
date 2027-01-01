//! The person keeps the document where its file says something else or was taken away, said of the file by its path. The
//! next round looks at both again and writes it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use tisty_core::api::syncing::linked::same_file;
use tisty_core::api::syncing::mirror::{
    Act, Answer as Told, Foreseen, Side, Why, foresee, unsigned,
};
use tisty_core::event::Whose;

use super::clashes::{self, Spotted, Table};
use super::keys;
use super::list::Looked;
use crate::answers::agents_chosen::as_led;
use crate::{Answer, Session};

/// `only_gone` leaves alone one that says something else. Gives back the files it was written down for: one that no
/// mirror of theirs would write then is not among them.
pub(crate) fn document_stays(
    session: &Session,
    by: &Whose,
    files: &[&Path],
    only_gone: bool,
) -> Answer<BTreeSet<PathBuf>> {
    let looked = Looked::now(session);
    let told = clashes::laid_out(&looked, &looked.wanted(), |table| {
        Ok(said(table, by, files, only_gone))
    })?;
    let its = told.iter().map(|(one, _)| one.at.clone()).collect();
    if !told.is_empty() {
        clashes::noted_down(&looked, told)?;
    }
    Ok(its)
}

fn said(table: &Table<'_>, by: &Whose, files: &[&Path], only_gone: bool) -> Vec<(Spotted, Told)> {
    let files: Vec<PathBuf> = files.iter().map(|at| as_led(at)).collect();
    let asked = |nth: usize, at: &Path| {
        let its = unsigned(table.things[nth].from).is_some_and(|(whose, _, _)| whose == *by);
        its && files.iter().any(|one| same_file(one, &as_led(at)))
    };
    let all = (table.seen.iter().enumerate())
        .filter(|(nth, seen)| asked(*nth, &seen.at))
        .filter_map(|(nth, seen)| {
            let wrote = || table.book.row(table.things[nth].spot()).is_some();
            let stands = match seen.there {
                Some(_) => !only_gone && differs(seen),
                None => wrote() && (seen.lost || seen.act == Act::Wait(Why::Gone) || goes(seen)),
            };
            let told = Told {
                keep: Side::Doc,
                here: seen.here.clone()?,
                there: seen.there.clone(),
                // They ask for this very file, so a folder left with none of its own is no disk that is away.
                anew: seen.lost,
            };
            (stands && seen.part.is_none()).then_some((nth, told))
        })
        .collect();
    that_write(table, all)
}

/// Whether the document goes over it already, or will once the person says of its passwords.
fn goes(seen: &Foreseen) -> bool {
    seen.act == Act::Write || keys::waits(seen)
}

/// Whether what waits, or would come in, is that the file moved. One told before and not written yet is told again.
fn differs(seen: &Foreseen) -> bool {
    let moved = match seen.act {
        Act::Bring | Act::Weave | Act::Write => true,
        Act::Wait(why) => matches!(
            why,
            Why::Asks
                | Why::Both
                | Why::Stranger
                | Why::Older
                | Why::Emptied
                | Why::OnlyOut
                | Why::NotBack
                | Why::Keys
                | Why::Secret
                | Why::Marked
                | Why::Showing
                | Why::TooBig
                | Why::Unfit
        ),
        _ => false,
    };
    moved && seen.here != seen.there
}

/// Only those a round would write once it is told. All are weighed at once, for a folder may have lost every one.
fn that_write(table: &Table<'_>, all: Vec<(usize, Told)>) -> Vec<(Spotted, Told)> {
    if all.is_empty() {
        return Vec::new();
    }
    let mut then = table.book.clone();
    for (nth, told) in &all {
        then.answer(table.things[*nth].spot(), told.clone());
    }
    let then = foresee(&table.looked.home(), &then, &table.things);
    let writes = |nth: usize| {
        // Its passwords are asked about once it is chosen, and those covered in the document are no words for a file.
        let open = then.get(nth).is_some_and(goes);
        open && keys::covered(table.book, &table.things[nth]) == 0
    };
    (all.into_iter())
        .filter(|(nth, _)| writes(*nth))
        .map(|(nth, told)| (Spotted::of(&table.seen[nth]), told))
        .collect()
}

#[cfg(test)]
#[path = "staying_test.rs"]
mod tests;
