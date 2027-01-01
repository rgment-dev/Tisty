//! Which files of a place are in sight, and where they are. The whole path is for the person alone.

use std::path::{Path, PathBuf};

use tisty_plugin::calls::files::{PlaceKind, PlaceUse};
use tisty_plugin::calls::things::Inside;
use tisty_plugin::placed::{Placed, Places};
use tisty_plugin::record::Installed;

use super::standing::{self, Here, on_this_computer};
use super::{all_of, granted, may, private_of};

/// Where a file of a place is, for the person alone: only in one they gave the plugin to read or to bring in from, and
/// never through a link that leads out of it.
fn whereabouts(
    here: &Here<'_>,
    record: &Installed,
    (one, once): (&Placed, bool),
    file: Option<&Inside>,
) -> Option<String> {
    let needs = |id| granted(record, id);
    let sees = [PlaceUse::Read, PlaceUse::In]
        .into_iter()
        .any(|its| one.uses.contains(&its) && may(&needs, &[its], one.kind, once).is_ok());
    let real = here.stands(one).real.filter(|_| sees)?;
    let Some(file) = file else {
        return Some(standing::shown(&one.at));
    };
    let within = |from: &Path| {
        let steps = file.as_str().split('/');
        steps.fold(from.to_owned(), |at, step| at.join(step))
    };
    let at = within(&real);
    let stays = match here.into(&at) {
        Ok(None) => one.distro.is_none(),
        Ok(Some((led, _))) => one.distro.as_ref().is_some_and(|its| its.id == led.id),
        Err(()) => false,
    };
    if one.kind != PlaceKind::Folder || !stays {
        return None;
    }
    let led = at.canonicalize().ok()?;
    let kind = match led.is_dir() {
        true => PlaceKind::Folder,
        false => PlaceKind::Files,
    };
    (led.starts_with(&real) && !here.barred(&led, kind)).then(|| standing::shown(&within(&one.at)))
}

/// A file as the plugin itself could name it, or nothing when it stands in no place it was given to read.
fn named_in(
    here: &Here<'_>,
    record: &Installed,
    (one, once): (&Placed, bool),
    at: &Path,
) -> Option<Inside> {
    let inside = |at: &Path| -> Option<Inside> {
        let steps = at.strip_prefix(&one.at).ok()?.components();
        let steps: Vec<_> = steps
            .map(|step| step.as_os_str().to_string_lossy())
            .collect();
        serde_json::from_value(steps.join("/").into()).ok()
    };
    let file = inside(at)?;
    // One not there yet is told as the nearest folder above it that is.
    let there = at
        .ancestors()
        .find(|up| std::fs::symlink_metadata(up).is_ok())?;
    let seen = match there == one.at {
        true => whereabouts(here, record, (one, once), None),
        false => whereabouts(here, record, (one, once), Some(&inside(there)?)),
    };
    seen.map(|_| file)
}

/// Of those files, each the plugin sees, by its place and its path in it.
pub(crate) fn seen_among(
    app: &tauri::AppHandle,
    window: &str,
    record: &Installed,
    all: &[PathBuf],
) -> Vec<(String, Inside)> {
    let private = private_of(app);
    let Ok((kept, once)) = all_of(app, &private, &record.id, window) else {
        return Vec::new();
    };
    let places = || {
        let lasting = kept.iter().map(|one| (one, false));
        lasting.chain(once.iter().map(|one| (one, true)))
    };
    let seen = on_this_computer(|here| {
        let named = |at: &PathBuf| {
            places().find_map(|(one, once)| {
                Some((one.id.clone(), named_in(here, record, (one, once), at)?))
            })
        };
        all.iter().filter_map(named).collect()
    });
    seen.unwrap_or_default()
}

/// In the place that lasts, or in the one of the same name for once when that one gives none.
pub fn led_to(
    here: &Here<'_>,
    record: &Installed,
    (kept, once): (&Places, &Places),
    place: &str,
    file: Option<&Inside>,
) -> Option<String> {
    [(kept, false), (once, true)]
        .into_iter()
        .find_map(|(all, once)| whereabouts(here, record, (all.get(place)?, once), file))
}

#[cfg(test)]
#[path = "seen_test.rs"]
mod tests;
