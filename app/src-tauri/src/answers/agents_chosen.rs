//! The document kept over a file of Agents. Once it went over, its mirrors are what writes, so they are told instead.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tisty_core::Paths;
use tisty_core::api::syncing::agents::{self, Ledger, Target};
use tisty_core::api::syncing::linked::same_file;
use tisty_core::api::syncing::mirror::Book;

use super::agents_sync::{self, Rounded, refused};
use crate::wiring::agents::{Homes, Placed};
use crate::{Answer, Session, held};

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
    // Joined with nothing, it would end in a separator.
    let rest = |(one, real): (&Path, PathBuf)| {
        Some(match at.strip_prefix(one).ok()? {
            rest if rest.as_os_str().is_empty() => real,
            rest => real.join(rest),
        })
    };
    there.and_then(rest).unwrap_or_else(|| at.to_owned())
}

/// Those of them that somebody took away and will be back.
pub(crate) fn made_again(session: &Session, gone: &[&Path]) -> Answer<BTreeSet<PathBuf>> {
    match gone.is_empty() {
        true => Ok(BTreeSet::new()),
        false => in_the_mirrors(session, gone, true),
    }
}

/// A file of the older book that no mirror keeps is still its own to take away.
pub(crate) fn of_no_mirror(paths: &Paths, target: Target) -> Target {
    let book = tisty_core::machine::here().and_then(|one| Book::open(&paths.mirrors(), &one).ok());
    let at = as_led(&target.at);
    let kept = |book: &Book| (book.rows()).any(|row| same_file(&as_led(&row.at), &at));
    match book.is_some_and(|book| !kept(&book)) {
        true => target.apart(),
        false => target,
    }
}

/// The documents whose files go in that folder of an assistant stay out of it.
pub(crate) fn left_to_them(session: &Session, folder: &Path) -> Answer<()> {
    #[cfg(tisty_flag = "plugin_api_next")]
    {
        use crate::plugin_next::mirror::staying::folder_left;
        folder_left(session, &crate::wiring::agents::whose(), folder)
    }
    #[cfg(not(tisty_flag = "plugin_api_next"))]
    {
        let _ = (session, folder);
        Ok(())
    }
}

/// Over the files an assistant already had in that folder, all of them or none.
pub(crate) fn written_over(session: &Session, folder: &Path, ours: &[Target]) -> Answer<()> {
    let other = |one: &&Target| match (std::fs::read(&one.at), agents::wanted(one)) {
        (Ok(now), Ok(wanted)) => now != wanted,
        (Err(why), _) => why.kind() != std::io::ErrorKind::NotFound,
        (_, Err(_)) => true,
    };
    let over: Vec<&Path> = (ours.iter().filter(other))
        .map(|one| one.at.as_path())
        .collect();
    #[cfg(tisty_flag = "plugin_api_next")]
    let told = {
        use crate::plugin_next::mirror::staying::folder_over;
        folder_over(session, &crate::wiring::agents::whose(), folder, &over)?
    };
    #[cfg(not(tisty_flag = "plugin_api_next"))]
    let told = {
        let _ = (session, folder, over);
        false
    };
    match told {
        true => Ok(()),
        false => Err(refused(agents::Refused::Held)),
    }
}

/// The answer to a file nobody places now.
pub(crate) fn loosened(
    session: &Mutex<Session>,
    homes: &Homes,
    here: &str,
    at: &str,
    away: bool,
) -> Answer<Rounded> {
    #[cfg(tisty_flag = "plugin_api_next")]
    if away && let Some(gone) = super::agents_drop::mirrored::loose_gone(session, homes, here, at)?
    {
        return forgotten(&held(session), homes, here, &gone);
    }
    agents_sync::loosened(&held(session), homes, here, at, away)
}

/// The mirror took it away, so all that is left is for the older book to know.
#[cfg(tisty_flag = "plugin_api_next")]
fn forgotten(session: &Session, homes: &Homes, here: &str, gone: &Target) -> Answer<Rounded> {
    let data = session.paths.data();
    let mut ledger = super::agents_ledger::open(&session.paths, here);
    agents_sync::unlead(data, &mut ledger, gone);
    ledger.forget(&gone.at);
    ledger.keep(data).map_err(refused)?;
    Ok(agents_sync::round_now(session, homes, &mut ledger))
}

/// What the person said of a document for this computer: the document, and whether it goes here.
pub(crate) type Said<'a> = (&'a str, bool);

/// A document taken out of this computer or let back in by the person, done with the session free.
pub(crate) fn choice_followed(
    session: &Mutex<Session>,
    homes: Option<&Homes>,
    (here, was): (&str, &Ledger),
    said: Said<'_>,
) -> Answer<()> {
    #[cfg(tisty_flag = "plugin_api_next")]
    {
        use super::agents_drop::mirrored::Choice;
        let choice = Choice::between(&held(session), homes, (here, was), said);
        choice.followed()?;
    }
    #[cfg(not(tisty_flag = "plugin_api_next"))]
    let _ = (session, homes, here, was, said);
    Ok(())
}

/// Moved back to where this computer reads, they go on there if they were taken out before.
pub(crate) fn let_back(session: &Session, ledger: &Ledger, files: &[String]) -> Answer<()> {
    #[cfg(tisty_flag = "plugin_api_next")]
    {
        use super::agents_drop::mirrored::Mirrored;
        let kept = Mirrored::of(session, ledger, &files.iter().cloned().collect());
        kept.map_or(Ok(()), |kept| kept.back())
    }
    #[cfg(not(tisty_flag = "plugin_api_next"))]
    {
        let _ = (session, ledger, files);
        Ok(())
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
