//! The person keeps the document where its file says something else or was taken away, said of the file by its path. The
//! next round looks at both again and writes it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use tisty_core::api::syncing::linked::same_file;
use tisty_core::api::syncing::mirror::{
    Act, Answer as Told, Book, Foreseen, Pause, Side, Why, foresee, named, unsigned,
};
use tisty_core::event::Whose;
use tisty_core::model::DocId;

use crate::answers::agents_chosen::{as_led, led_to};
use crate::plugins::kept::mirrors::clashes::{Spotted, Table};
use crate::plugins::kept::mirrors::keys;
use crate::plugins::kept::mirrors::list::Looked;
use crate::plugins::running::mirrors::answering::{laid_out, noted_down};
use crate::{Answer, Refusal, Session};

/// `only_gone` leaves alone one that says something else. Gives back the files it was written down for: one that no
/// mirror of theirs would write then is not among them.
pub(crate) fn document_stays(
    session: &Session,
    by: &Whose,
    files: &[&Path],
    only_gone: bool,
) -> Answer<BTreeSet<PathBuf>> {
    let looked = Looked::now(session);
    let told = laid_out(&looked, &looked.wanted(), |table| {
        Ok(said(table, by, files, only_gone))
    })?;
    let its = told.iter().map(|(one, _)| one.at.clone()).collect();
    if !told.is_empty() {
        noted_down(&looked, told)?;
    }
    Ok(its)
}

/// Nothing of theirs goes to that folder any more.
pub(crate) fn folder_left(session: &Session, by: &Whose, folder: &Path) -> Answer<()> {
    let looked = Looked::now(session);
    let all = laid_out(&looked, &looked.wanted(), |table| {
        Ok(going_to(table, by, folder))
    })?;
    match all.is_empty() {
        true => Ok(()),
        false => changed(&looked, |book| paused(book, &all, true)),
    }
}

/// What goes to that folder goes again, over those files of it. Gives back whether it will over every one: if not,
/// nothing is told.
pub(crate) fn folder_over(
    session: &Session,
    by: &Whose,
    folder: &Path,
    files: &[&Path],
) -> Answer<bool> {
    let looked = Looked::now(session);
    let told = laid_out(&looked, &looked.wanted(), |table| {
        Ok(all_over(table, by, folder, files))
    })?;
    let Some((parts, told)) = told else {
        return Ok(false);
    };
    changed(&looked, |book| {
        paused(book, &parts, false);
        for (one, said) in told {
            book.answer(one.spot(), said);
        }
    })?;
    Ok(true)
}

type Over = (BTreeSet<Pause>, Vec<(Spotted, Told)>);

fn all_over(table: &Table<'_>, by: &Whose, folder: &Path, files: &[&Path]) -> Option<Over> {
    let parts = going_to(table, by, folder);
    if parts.is_empty() {
        return None;
    }
    let mut book = table.book.clone();
    paused(&mut book, &parts, false);
    let told = table.with(&book, |then| said(then, by, files, false));
    let every = files.iter().map(|at| as_led(at)).all(|at| {
        let mut all = told.iter();
        all.any(|(one, _)| same_file(&as_led(&one.at), &at))
    });
    every.then_some((parts, told))
}

/// Each of those files is for that document, over the others that go to it.
pub(crate) fn document_over(looked: &Looked, by: &Whose, all: &[(PathBuf, DocId)]) -> Answer<()> {
    let told = laid_out(looked, &looked.wanted(), |table| {
        Ok(over_others(table, by, all))
    })?;
    if told.is_empty() {
        return Ok(());
    }
    changed(looked, |book| {
        for (one, over) in &told {
            book.choose(one.spot(), &one.doc, over.iter().map(String::as_str));
        }
    })
}

fn over_others(
    table: &Table<'_>,
    by: &Whose,
    all: &[(PathBuf, DocId)],
) -> Vec<(Spotted, BTreeSet<String>)> {
    let all: Vec<(PathBuf, String)> = (all.iter())
        .map(|(at, doc)| (as_led(at), doc.to_string()))
        .collect();
    let its = |one: &Foreseen| {
        let at = as_led(&one.at);
        let mut all = all.iter();
        all.any(|(file, doc)| *doc == one.doc && same_file(file, &at))
    };
    (table.seen.iter().enumerate())
        .filter(|(nth, one)| one.part.is_none() && is_of(table, *nth, by) && its(one))
        .filter_map(|(_, one)| {
            let others = (table.seen.iter())
                .filter(|it| it.part.is_none() && it.doc != one.doc && it.at == one.at);
            let over: BTreeSet<String> = others.map(|it| it.doc.clone()).collect();
            (!over.is_empty()).then(|| (Spotted::of(one), over))
        })
        .collect()
}

fn changed(looked: &Looked, how: impl FnOnce(&mut Book)) -> Answer<()> {
    let unread = || Refusal::of("clashUnread");
    let machine = looked.machine().ok_or_else(unread)?;
    Book::change(&looked.home(), machine, how).map_err(|_| unread())
}

fn paused(book: &mut Book, all: &BTreeSet<Pause>, on: bool) {
    for one in all {
        book.pause_aside(one.clone(), on);
    }
}

fn is_of(table: &Table<'_>, nth: usize, by: &Whose) -> bool {
    unsigned(table.things[nth].from).is_some_and(|(whose, _, _)| whose == *by)
}

fn going_to(table: &Table<'_>, by: &Whose, folder: &Path) -> BTreeSet<Pause> {
    let folder = led_to(folder);
    let all = table.things.iter().filter_map(|one| {
        let (whose, key, place) = unsigned(one.from)?;
        let its = whose == *by && within(&as_led(&one.at), &folder);
        its.then(|| Pause {
            mirror: named(by, key),
            doc: Some(one.doc.to_owned()),
            place: Some(place.to_owned()),
        })
    });
    all.collect()
}

fn within(at: &Path, folder: &Path) -> bool {
    at.ancestors().any(|one| same_file(one, folder))
}

fn said(table: &Table<'_>, by: &Whose, files: &[&Path], only_gone: bool) -> Vec<(Spotted, Told)> {
    let files: Vec<PathBuf> = files.iter().map(|at| as_led(at)).collect();
    let asked = |nth: usize, at: &Path| {
        let at = as_led(at);
        is_of(table, nth, by) && files.iter().any(|one| same_file(one, &at))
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
