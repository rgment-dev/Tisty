//! The places outside Tisty a person chose for a plugin: what is kept of each, and what the plugin may do in it. A plugin
//! learns a name for each, and never where it is.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use tauri::Manager;
use tisty_core::api::syncing::agents;
use tisty_core::api::syncing::mirror::Book;
use tisty_core::event::Whose;
use tisty_plugin::bridge::{holds, missing};
use tisty_plugin::calls::files::{PlaceCard, PlaceKind, PlaceUse};
use tisty_plugin::calls::{Fault, Listed, Refused};
use tisty_plugin::placed::{Placed, Places};
use tisty_plugin::record::Installed;

use crate::{Session, held};

pub mod asked;
pub mod carried;
pub mod led;
pub mod reading;
pub mod seen;
pub mod standing;
pub mod within;
pub mod worked;

use asked::Placing;
use standing::{Here, on_this_computer};

/// As `Paths::plugin_places` has it.
const KEPT: &str = "addon-places";
/// As `Paths::mirrors` has it.
const MIRRORS: &str = "mirrors";
const OF_THE_OLD_ROUND: &str = "agents";

fn locked<T>(one: &Mutex<T>) -> MutexGuard<'_, T> {
    one.lock().unwrap_or_else(PoisonError::into_inner)
}

fn file(private: &Path, id: &str) -> PathBuf {
    private.join(KEPT).join(format!("{id}.json"))
}

static WRITING: Mutex<()> = Mutex::new(());
static TURNS: AtomicU64 = AtomicU64::new(0);

/// Goes up each time what the person gives or takes back changes, so whoever listens to a folder lets go at once.
pub fn turns() -> u64 {
    TURNS.load(Ordering::Acquire)
}

// One that is there and cannot be read is never taken for an empty one: what the person chose would be written over.
pub(crate) fn read(private: &Path, id: &str) -> Result<Places, Refused> {
    match std::fs::read(file(private, id)) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| Refused::Failed),
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => Ok(Places::default()),
        Err(_) => Err(Refused::Failed),
    }
}

/// The places a plugin was given for good. None of those for one time alone is among them.
pub fn lasting(private: &Path, id: &str) -> Result<Places, Refused> {
    read(private, id)
}

pub fn changed<T>(
    private: &Path,
    id: &str,
    change: impl FnOnce(&mut Places) -> Result<T, Refused>,
) -> Result<T, Refused> {
    let _one = locked(&WRITING);
    let mut all = read(private, id)?;
    let told = change(&mut all)?;
    let at = file(private, id);
    let written = || -> tisty_core::Result<()> {
        if let Some(folder) = at.parent() {
            std::fs::create_dir_all(folder)?;
        }
        tisty_core::store::write_atomic(&at, &serde_json::to_vec(&all)?)
    };
    written().map_err(|_| Refused::Failed)?;
    TURNS.fetch_add(1, Ordering::AcqRel);
    Ok(told)
}

/// A removed plugin takes with it what the person chose for it, and their yes to what it kept there: another one with its
/// id finds nothing.
pub fn forget(private: &Path, id: &str) -> std::io::Result<()> {
    ungranted(private, id, None)?;
    let _one = locked(&WRITING);
    TURNS.fetch_add(1, Ordering::AcqRel);
    match std::fs::remove_file(file(private, id)) {
        Err(why) if why.kind() != std::io::ErrorKind::NotFound => Err(why),
        _ => Ok(()),
    }
}

/// The person chooses these places on this computer, so a no they said to any of them is no more.
pub fn chosen_here<'a>(
    private: &Path,
    id: &str,
    places: impl Iterator<Item = &'a str>,
) -> std::io::Result<()> {
    let Some(here) = tisty_core::machine::here() else {
        return Ok(());
    };
    Book::take_back(&private.join(MIRRORS), &here, |book| {
        for place in places {
            for loose in [false, true] {
                let plugin = id.to_owned();
                book.take_in(&Whose { plugin, loose }, place);
            }
        }
    })
    .map_err(|why| std::io::Error::other(format!("{why:?}")))
}

/// Takes back the yes to the mirrors of a plugin, or to one place of theirs. By its id alone, whoever vouches for it.
fn ungranted(private: &Path, id: &str, place: Option<&str>) -> std::io::Result<()> {
    // With no name for this computer no yes was ever kept on it.
    let Some(here) = tisty_core::machine::here() else {
        return Ok(());
    };
    let of = |loose| Whose {
        plugin: id.to_owned(),
        loose,
    };
    Book::take_back(&private.join(MIRRORS), &here, |book| {
        for whose in [of(false), of(true)] {
            match place {
                Some(place) => book.ungrant_place(&whose, place),
                None => book.ungrant_all(&whose),
            }
        }
    })
    .and_then(|()| match id == OF_THE_OLD_ROUND {
        // Theirs may be in the old book alone, from before there were mirrors.
        true => {
            let mirrors = private.join(MIRRORS);
            agents::spent(&mirrors, &here, &of(false), place)?;
            place.map_or(Ok(()), |place| {
                worked::spent(&mirrors, &here, &of(false), place)
            })
        }
        false => Ok(()),
    })
    .map_err(|why| std::io::Error::other(format!("{why:?}")))
}

fn permission(one: PlaceUse, kind: PlaceKind, once: bool) -> &'static [&'static str] {
    match one {
        PlaceUse::Read if once && kind == PlaceKind::Files => &["files.pick", "files.read"],
        PlaceUse::Read => &["files.read"],
        PlaceUse::In => &["mirror.in"],
        PlaceUse::Out => &["mirror.out"],
        PlaceUse::Obeyed => &["mirror.obeyed"],
        PlaceUse::Runnable => &["mirror.runnable"],
    }
}

/// A yes to one permission of a plugin, or what it is told without it.
pub type Needs<'a> = &'a dyn Fn(&'static str) -> Result<(), Refused>;

/// Everything it means to do there has to be the plugin's to do already: the sheet gives a place, never a permission.
pub fn may(
    needs: Needs<'_>,
    uses: &[PlaceUse],
    kind: PlaceKind,
    once: bool,
) -> Result<(), Refused> {
    for one in uses {
        let any = permission(*one, kind, once);
        if any.iter().all(|id| needs(id).is_err()) {
            needs(any[0])?;
        }
    }
    Ok(())
}

pub fn card(here: &Here<'_>, one: &Placed, once: bool) -> PlaceCard {
    PlaceCard {
        place: one.id.clone(),
        title: one.title.clone(),
        kind: one.kind,
        uses: one.uses.clone(),
        once,
        state: here.stands(one).state,
        suggested: one.suggested.as_ref().map(|told| told.name.clone()),
        distro: one.distro.as_ref().map(|distro| distro.name.clone()),
    }
}

/// Whether one more permission, which no place gives, is the plugin's.
pub fn granted(record: &Installed, id: &'static str) -> Result<(), Refused> {
    match holds(record, id) {
        true => Ok(()),
        false => Err(Refused::Lacks(missing(record, id))),
    }
}

pub fn private_of(app: &tauri::AppHandle) -> PathBuf {
    held(&app.state::<Mutex<Session>>()).paths.private()
}

pub fn all_of(
    app: &tauri::AppHandle,
    private: &Path,
    id: &str,
    window: &str,
) -> Result<(Places, Places), Refused> {
    let once = app.state::<Placing>().for_once(id, window);
    Ok((read(private, id)?, once))
}

/// Whether the plugin keeps that place, and has it for more than this once.
pub fn stays(app: &tauri::AppHandle, id: &str, place: &str) -> bool {
    let private = private_of(app);
    read(&private, id).is_ok_and(|all| all.get(place).is_some())
}

pub fn list(app: &tauri::AppHandle, window: &str, id: &str) -> Result<Listed<PlaceCard>, Fault> {
    let private = private_of(app);
    let (kept, for_once) = all_of(app, &private, id, window)?;
    let all = on_this_computer(|here| {
        let lasting = kept.iter().map(|one| card(here, one, false));
        lasting
            .chain(for_once.iter().map(|one| card(here, one, true)))
            .collect()
    });
    Ok(Listed::whole(all.ok_or(Refused::Failed)?))
}

/// The place of that name the person chose for good, when it may do all of that in it.
pub fn chosen_for(
    private: &Path,
    record: &Installed,
    uses: &[PlaceUse],
    place: &str,
) -> Result<Placed, Refused> {
    let one = read(private, &record.id)?
        .get(place)
        .cloned()
        .ok_or(Refused::Missing)?;
    may(&|id| granted(record, id), uses, one.kind, false)?;
    match uses.iter().all(|all| one.uses.contains(all)) {
        true => Ok(one),
        false => Err(Refused::Unapproved),
    }
}

/// The place of that name the person let the plugin read, for good or for this time.
pub fn to_read(
    app: &tauri::AppHandle,
    window: &str,
    (id, needs): (&str, Needs<'_>),
    place: &str,
) -> Result<Placed, Refused> {
    let private = private_of(app);
    let (kept, for_once) = all_of(app, &private, id, window)?;
    readable(needs, &kept, &for_once, place)
}

/// The places the person chose for this time on that window.
pub fn for_once(app: &tauri::AppHandle, window: &str, id: &str) -> Places {
    app.state::<Placing>().for_once(id, window)
}

/// The same as `to_read`, for whoever has the ones chosen for this time.
pub fn to_read_among(
    private: &Path,
    record: &Installed,
    for_once: &Places,
    place: &str,
) -> Result<Placed, Refused> {
    let needs = |id| granted(record, id);
    readable(&needs, &read(private, &record.id)?, for_once, place)
}

fn readable(
    needs: Needs<'_>,
    kept: &Places,
    for_once: &Places,
    place: &str,
) -> Result<Placed, Refused> {
    let mut why = Refused::Missing;
    for (all, once) in [(kept, false), (for_once, true)] {
        let Some(one) = all.get(place) else {
            continue;
        };
        if !one.uses.contains(&PlaceUse::Read) {
            why = Refused::Unapproved;
            continue;
        }
        match may(needs, &[PlaceUse::Read], one.kind, once) {
            Ok(()) => return Ok(one.clone()),
            Err(lacks) => why = lacks,
        }
    }
    Err(why)
}

/// `named` is the one the person was asked about by its name, which stands whatever else leads there.
pub fn kept(
    all: &mut Places,
    chosen: Vec<Placed>,
    named: Option<&str>,
) -> Result<Vec<Placed>, Refused> {
    // The same folder looked for twice is one place, which may do more.
    let mut new = chosen;
    let by_hand = |one: &&mut Placed| one.suggested.is_none() && named != Some(one.id.as_str());
    for one in new.iter_mut().filter(by_hand) {
        let twin = all.iter().find(|old| {
            old.suggested.is_none()
                && old.real == one.real
                && old.kind == one.kind
                && old.distro == one.distro
        });
        if let Some(old) = twin
            && all.get(&one.id).is_none()
        {
            one.id = old.id.clone();
        }
    }
    if !all.fits(&new) {
        return Err(Refused::Full);
    }
    let ids: Vec<String> = new.iter().map(|one| one.id.clone()).collect();
    for one in new {
        all.keep(one);
    }
    Ok(ids.iter().filter_map(|id| all.get(id)).cloned().collect())
}

/// The yes goes first: cut in between, nothing is written there and the place is still in sight to take away.
pub fn taken_away(private: &Path, id: &str, place: &str) -> Result<(), Refused> {
    ungranted(private, id, Some(place)).map_err(|_| Refused::Failed)?;
    changed(private, id, |all| {
        all.forget(place);
        Ok(())
    })
}

#[cfg(test)]
#[path = "placed_test.rs"]
mod tests;
