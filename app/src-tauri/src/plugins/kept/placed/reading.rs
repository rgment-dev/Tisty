//! What a file of a place says, and where it is. It is judged as it stands now, each time.

use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

use tisty_core::api::sharing::veiled::{Hides, VeilKey, veiled};
use tisty_core::api::syncing::holes;
use tisty_plugin::calls::files::{PlaceKind, PlaceState};
use tisty_plugin::calls::{Cause, Lacks, Refused};
use tisty_plugin::closed::{self, Shut};
use tisty_plugin::placed::Placed;

use super::standing::{Here, on_this_computer, same};
use crate::platform::{Current, Facts};
use crate::plugins::kept::os_folders::Doors;

pub(crate) type Unasked<'a> = &'a dyn Fn(&Path) -> Option<Lacks>;

/// Where a file or a folder of a place is, judged as it stands now: nothing below the place may be a link, and what
/// keeps passwords or keys, or is Tisty's, is shut though the place holds it.
pub(crate) fn reached(
    here: &Here<'_>,
    place: &Placed,
    inside: Option<&str>,
    unasked: Unasked<'_>,
) -> Result<PathBuf, Refused> {
    let stood = here.stands(place);
    let mut at = match (stood.state, stood.real) {
        (PlaceState::Ready | PlaceState::Moved, Some(real)) => real,
        (state, _) => return Err(unopened(state)),
    };
    let Some(inside) = inside else {
        return Ok(at);
    };
    // There a colon names another content of the same file, which no list tells of.
    if place.kind == PlaceKind::Files || (Current::BACKSLASH_PATHS && inside.contains(':')) {
        return Err(Refused::Missing);
    }
    // Step by step, and shut before it is looked for: whether something is there is told of nothing past a link, nor
    // of what is shut.
    for step in inside.split('/') {
        at.push(step);
        if Current::BACKSLASH_PATHS && reads_as_another(step) && !is_listed(&at) {
            // By its name alone, there or not.
            let keys = [true, false].map(|folder| closed::path(&at, folder) == Some(Shut::Keys));
            return Err(match keys.contains(&true) {
                true => Refused::Unfit,
                false => Refused::Missing,
            });
        }
        let told = std::fs::symlink_metadata(&at);
        let shut = |kind| here.barred(&at, kind);
        let barred = match &told {
            Ok(told) if told.is_dir() => shut(PlaceKind::Folder),
            Ok(_) => shut(PlaceKind::Files),
            Err(_) => shut(PlaceKind::Folder) || shut(PlaceKind::Files),
        };
        if barred {
            return Err(Refused::Unfit);
        }
        if let Some(lacks) = unasked(&at) {
            return Err(Refused::Lacks(lacks));
        }
        let told = told.map_err(|why| missed(&why))?;
        if told.is_symlink() || std::fs::read_link(&at).is_ok() {
            return Err(Refused::For(Cause::Link));
        }
    }
    // Another way to write it is refused as a link is: only one way is judged.
    match same(&at.canonicalize().map_err(|why| missed(&why))?, &at) {
        true => Ok(at),
        false => Err(Refused::For(Cause::Link)),
    }
}

pub(super) fn unopened(state: PlaceState) -> Refused {
    match state {
        PlaceState::Moved => Refused::For(Cause::Link),
        PlaceState::Stopped => Refused::NotRunning,
        PlaceState::Barred => Refused::Barred,
        _ => Refused::Missing,
    }
}

/// Windows takes a short name for the long one, and drops the dots a name ends with: a file is there under its own alone.
fn reads_as_another(name: &str) -> bool {
    name.contains('~') || name.ends_with(['.', ' '])
}

fn is_listed(at: &Path) -> bool {
    let all = at
        .parent()
        .and_then(|folder| std::fs::read_dir(folder).ok());
    all.is_some_and(|all| all.flatten().any(|one| same(&one.path(), at)))
}

pub fn missed(why: &std::io::Error) -> Refused {
    match why.kind() {
        ErrorKind::PermissionDenied => Refused::Barred,
        _ => Refused::Missing,
    }
}

/// This computer as a place is looked at on it, and what the system would ask the person about.
pub(crate) fn looking<T>(
    private: &Path,
    place: &Placed,
    look: impl FnOnce(&Here<'_>, Unasked<'_>) -> Result<T, Refused>,
) -> Result<T, Refused> {
    let doors = Doors::here(private);
    on_this_computer(|here| {
        // Choosing a folder the system guards already asked about it, so only others are asked about here.
        let guarded = |at: &Path| doors.unasked(Some(&here.home), at);
        let chosen = guarded(&place.real).is_some();
        let unasked = |at: &Path| guarded(at).filter(|_| !chosen);
        look(here, &unasked)
    })
    .ok_or(Refused::Failed)?
}

/// Whose marks a file of a place carries, for that plugin.
pub fn about(plugin: &str, place: &str, inside: &str) -> String {
    format!("{plugin}\0{place}\0{inside}")
}

/// The words of a file as `files.read` covers them for that plugin.
pub(crate) fn covered_as_read(
    key: &VeilKey,
    (plugin, place, inside): (&str, &str, &str),
    text: &str,
) -> String {
    let name = inside.rsplit('/').next().unwrap_or(inside);
    let seal = key.seal(about(plugin, place, inside));
    veiled(text, Hides::of(name), &seal).text
}

/// The bytes of a file, through one handle. It is judged again once they are here: what was swapped in meanwhile, by
/// a link or by another file, is given to nobody.
pub fn taken(
    here: &Here<'_>,
    place: &Placed,
    inside: Option<&str>,
    most: u64,
    unasked: Unasked<'_>,
) -> Result<(PathBuf, Vec<u8>), Refused> {
    let at = reached(here, place, inside, unasked)?;
    let told = std::fs::symlink_metadata(&at).map_err(|why| missed(&why))?;
    if !told.is_file() {
        return Err(Refused::Missing);
    }
    if told.len() > most {
        return Err(Refused::TooBig);
    }
    // Reading one a cloud left behind would bring it down, and nobody asked for that.
    if holes::a_hole(&at) {
        return Err(Refused::Behind);
    }
    let file = std::fs::File::open(&at).map_err(|why| missed(&why))?;
    let opened = file.metadata().map_err(|_| Refused::Missing)?;
    let mut bytes = Vec::new();
    file.take(most + 1)
        .read_to_end(&mut bytes)
        .map_err(|why| missed(&why))?;
    if bytes.len() as u64 > most {
        return Err(Refused::TooBig);
    }
    let again = reached(here, place, inside, unasked)?;
    let now = std::fs::symlink_metadata(&again).map_err(|_| Refused::Changed)?;
    let still = again == at
        && now.is_file()
        && opened.is_file()
        && now.len() == opened.len()
        && now.modified().ok() == opened.modified().ok();
    still.then_some((at, bytes)).ok_or(Refused::Changed)
}
