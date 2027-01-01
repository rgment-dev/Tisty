//! The document kept over a file of Agents. Once it went over, its mirrors are what writes, so they are told instead.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use tisty_core::api::syncing::agents::{self, Ledger, Target};
use tisty_core::api::syncing::linked::same_file;
use tisty_core::api::syncing::mirror::Book;

use super::agents_sync::refused;
use crate::wiring::agents::Placed;
use crate::{Answer, Session};

/// Over what the file says now.
pub(crate) fn document_over(session: &Session, ledger: &mut Ledger, target: &Target) -> Answer<()> {
    if !agents::the_mirrors(ledger, target) {
        return agents::overwrite(session.paths.data(), ledger, target).map_err(refused);
    }
    agents::overwritable(ledger, target).map_err(refused)?;
    match in_the_mirrors(session, &[&target.at], false)?.is_empty() {
        true => Err(refused(agents::Refused::Held)),
        false => Ok(()),
    }
}

/// Those somebody took away whole, with nothing beside them changed by hand. The older book is told nothing of a file that a
/// mirror wrote first, so the mirrors say of that one.
pub(crate) fn taken_away<'a>(
    mirrors: &Path,
    ledger: &Ledger,
    all: &'a [Placed],
) -> Vec<&'a Target> {
    let (mut gone, unsure): (Vec<_>, Vec<_>) = (all.iter().map(|one| &one.target))
        .filter(|one| agents::vanished(ledger, one) || agents::unwritten(ledger, one))
        .partition(|one| agents::vanished(ledger, one));
    if unsure.is_empty() {
        return gone;
    }
    let book = tisty_core::machine::here().and_then(|one| Book::open(mirrors, &one).ok());
    let wrote: Vec<PathBuf> = (book.iter().flat_map(Book::rows))
        .filter(|row| !row.only_in())
        .map(|row| as_led(&row.at))
        .collect();
    let its = |at: &Path| wrote.iter().any(|one| same_file(one, &as_led(at)));
    gone.extend(unsure.into_iter().filter(|one| its(&one.at)));
    gone
}

/// By the folder a link leads to, since a mirror may have been given it by another name.
pub(crate) fn as_led(at: &Path) -> PathBuf {
    match (at.parent(), at.file_name()) {
        (Some(folder), Some(name)) => led_to(folder).join(name),
        _ => at.to_owned(),
    }
}

/// A folder by where it is, though the last of it is not there any more.
pub(crate) fn led_to(at: &Path) -> PathBuf {
    let there = (at.ancestors()).find_map(|one| Some((one, std::fs::canonicalize(one).ok()?)));
    let rest = |(one, real): (&Path, PathBuf)| Some(real.join(at.strip_prefix(one).ok()?));
    there.and_then(rest).unwrap_or_else(|| at.to_owned())
}

/// Those of them that somebody took away and will be back.
pub(crate) fn made_again(session: &Session, gone: &[&Path]) -> Answer<BTreeSet<PathBuf>> {
    match gone.is_empty() {
        true => Ok(BTreeSet::new()),
        false => in_the_mirrors(session, gone, true),
    }
}

#[cfg(tisty_flag = "plugin_api_next")]
fn in_the_mirrors(
    session: &Session,
    files: &[&Path],
    only_gone: bool,
) -> Answer<BTreeSet<PathBuf>> {
    let agents = crate::wiring::agents::whose();
    crate::plugin_next::mirror::staying::document_stays(session, &agents, files, only_gone)
}

#[cfg(not(tisty_flag = "plugin_api_next"))]
fn in_the_mirrors(_: &Session, _: &[&Path], _: bool) -> Answer<BTreeSet<PathBuf>> {
    Ok(BTreeSet::new())
}

#[cfg(test)]
#[path = "agents_chosen_test.rs"]
mod tests;
