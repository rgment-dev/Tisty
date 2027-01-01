//! The folders Agents wrote in before places had names, by what its own book of this computer says and nothing else.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use tisty_core::api::syncing::agents::{self, Ledger, Links};
use tisty_core::api::syncing::mirror::{Book, Unread, named, signed};
use tisty_core::event::Whose;
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::Refused;
use tisty_plugin::calls::files::PlaceUse;
use tisty_plugin::closed::{Shut, written};
use tisty_plugin::placed::{Leads, Suggested, id_of};
use tisty_plugin::record::Installed;

use super::carried::Used;
use super::standing::Here;
use crate::plugins::kept::synced::whose;
use crate::wiring::places::Registered;
use crate::wiring::skill_readers::dedicated_id;

pub const WSL: &str = "platform.wsl";
const SKILLS: &str = "skills/";

/// Where the books of this computer are, and the name it goes by in them.
#[derive(Clone, Copy)]
pub struct Books<'a> {
    pub data: &'a Path,
    pub mirrors: &'a Path,
    pub machine: &'a str,
}

/// Each folder the yes of before covers and was written in. A distribution has a yes of its own, and one that is stopped
/// is left for another time.
#[allow(clippy::disallowed_methods)]
pub fn worked(here: &Here<'_>, record: &Installed, books: Books<'_>) -> Result<Vec<Used>, Refused> {
    let book = Book::open(books.mirrors, books.machine).map_err(|_| Refused::Failed)?;
    let (links, by) = (agents::links(), whose(record));
    let mut all = Vec::new();
    let mut look = |ledger: &Ledger, roots: &Roots, inside: Option<&Registered>| {
        for (name, ran) in written_in(ledger, &links, roots) {
            let id = id_of(&name, inside.map(|one| one.name.as_str()), None);
            // One turned off here is carried over as a pause. Nothing carries those of a distribution.
            let waits = inside.is_some() && !ledger.syncs(assistant_of(&name));
            if !waits && !taken_back(&book, &by, &links, (&name, &id)) {
                all.push(Used {
                    at: links.places[&name].clone(),
                    uses: uses(record, inside.is_some(), ran),
                    inside: inside.cloned(),
                    name,
                });
            }
        }
    };
    let ledger = Ledger::open(books.data, books.machine);
    look(&ledger, &roots(&links, &here.home, here.env), None);
    if !holds(record, WSL) {
        return Ok(all);
    }
    for (distro, _) in here.distros().iter().filter(|(_, runs)| *runs) {
        let ledger = Ledger::of_distro(books.data, books.machine, &distro.id);
        let Some(ledger) = ledger.filter(Ledger::consented) else {
            continue;
        };
        if let Some(home) = here.home_in(distro) {
            look(&ledger, &roots(&links, &home, &|_| None), Some(distro));
        }
    }
    Ok(all)
}

type Roots = BTreeMap<String, PathBuf>;

fn roots(links: &Links, home: &Path, env: &dyn Fn(&str) -> Option<PathBuf>) -> Roots {
    let led = |said: &str| match Suggested::read(said)?.leads(home, env)? {
        Leads::To(at) => Some(at),
        Leads::Among(..) => None,
    };
    let all = links.places.iter();
    all.filter_map(|(name, said)| Some((name.clone(), led(said)?)))
        .collect()
}

// Nothing ever came back from a distribution.
fn uses(record: &Installed, inside: bool, ran: bool) -> Vec<PlaceUse> {
    let more = [
        (!inside, PlaceUse::In, "mirror.in"),
        (true, PlaceUse::Obeyed, "mirror.obeyed"),
        (ran, PlaceUse::Runnable, "mirror.runnable"),
    ];
    let more = more
        .into_iter()
        .filter(|(did, _, permission)| *did && holds(record, permission));
    std::iter::once(PlaceUse::Out)
        .chain(more.map(|(_, one, _)| one))
        .collect()
}

/// The places with a document of Agents written in them, and whether another program runs one of those files.
fn written_in(ledger: &Ledger, links: &Links, roots: &Roots) -> BTreeMap<String, bool> {
    let mut all = BTreeMap::new();
    if !ledger.consented() {
        return all;
    }
    let readers = ledger.readers();
    for (at, files) in ledger.written_files() {
        // The skills Tisty brings have another yes.
        let theirs = files.iter().all(|one| agents::builtin(one));
        // Nor does one the person deleted, or chose to leave with its program.
        if theirs || ledger.stays(at) || at.symlink_metadata().is_err() {
            continue;
        }
        let runs = written(at) == Some(Shut::Runs);
        for name in places_of(at, links, roots, &readers) {
            *all.entry(name.to_owned()).or_default() |= runs;
        }
    }
    all
}

/// One folder may have two names, and another inside it its own: only the inmost one counts.
fn places_of<'a>(
    at: &Path,
    links: &Links,
    roots: &'a Roots,
    readers: &BTreeSet<String>,
) -> Vec<&'a str> {
    let over = roots.iter().filter(|(_, root)| at.starts_with(root));
    let Some((_, inmost)) = over.max_by_key(|(_, root)| root.components().count()) else {
        return Vec::new();
    };
    let steps = at.strip_prefix(inmost).into_iter().flat_map(Path::iter);
    let steps: Vec<_> = steps.map(|one| one.to_string_lossy()).collect();
    let inside = steps.join("/");
    let takes = |name: &str| {
        let mut to = links.mirrors.values().flat_map(|link| &link.to);
        to.any(|to| {
            let fixed = to.at.split('{').next().unwrap_or_default();
            to.place == name && inside.starts_with(fixed)
        })
    };
    let named: Vec<&str> = (roots.iter())
        .filter(|(_, root)| *root == inmost)
        .map(|(name, _)| name.as_str())
        .collect();
    let meant: Vec<&str> = named.iter().copied().filter(|one| takes(one)).collect();
    // These get the skills for all by a yes each.
    let let_in = |name: &&str| {
        let reader = dedicated_id(assistant_of(name));
        !inside.starts_with(SKILLS) || reader.is_none_or(|one| readers.contains(one))
    };
    let all = if meant.is_empty() { named } else { meant };
    all.into_iter().filter(let_in).collect()
}

fn assistant_of(place: &str) -> &str {
    place.split_once('-').map_or(place, |(one, _)| one)
}

fn mirrors_to(links: &Links, by: &Whose, place: &str) -> Vec<String> {
    let goes = links.mirrors.iter();
    goes.filter(|(_, link)| link.to.iter().any(|to| to.place == place))
        .map(|(key, _)| named(by, key))
        .collect()
}

// What stands for a place in every distribution, whichever there are.
fn in_all(name: &str) -> String {
    format!("{name}@")
}

/// Whether the yes to that place was already counted once, or is no more, or the person left it out on this computer.
fn taken_back(book: &Book, by: &Whose, links: &Links, (name, id): (&str, &str)) -> bool {
    let all = mirrors_to(links, by, name);
    let gone = |one: &String| {
        book.is_spent(&signed(one, id))
            || (id != name && book.is_spent(&signed(one, &in_all(name))))
            || book.left_out(one, id)
    };
    all.iter().any(gone) || all.iter().all(|one| book.is_spent(one))
}

/// The person took away one in a distribution, or the whole plugin: no mirror names those, and none is kept again on its
/// own.
pub fn spent(mirrors: &Path, machine: &str, by: &Whose, place: Option<&str>) -> Result<(), Unread> {
    let links = agents::links();
    let gone: Vec<(&str, String)> = match place {
        Some(place) => (place.split_once('@').into_iter())
            .map(|(name, _)| (name, place.to_owned()))
            .collect(),
        None => (links.places.keys())
            .map(|name| (name.as_str(), in_all(name)))
            .collect(),
    };
    if gone.is_empty() {
        return Ok(());
    }
    let told = Book::change(mirrors, machine, |book| {
        for (name, place) in &gone {
            for mirror in mirrors_to(&links, by, name) {
                book.never_began(&mirror, Some(place));
            }
        }
    });
    match told {
        // As in what gives nothing back: no yes is read from it.
        Err(Unread::Damaged) => Ok(()),
        told => told,
    }
}

#[cfg(test)]
#[path = "worked_test.rs"]
mod tests;
