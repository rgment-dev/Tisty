//! What the person does with the places of a plugin, in the sheet and in Settings, and who is told that they changed.

use std::path::Path;

use serde::Serialize;
use tisty_plugin::calls::Refused;
use tisty_plugin::calls::files::{PlaceCard, PlaceState, PlaceUse};
use tisty_plugin::calls::things::Inside;
use tisty_plugin::placed::{Placed, Places};
use tisty_plugin::watching::PLACES;

use crate::plugins::door::passing::let_go;
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::mirrors::waking::{Wake, wake};
use crate::plugins::kept::passing::kept as passed;
use crate::plugins::kept::placed::asked::{Placing, asked_now};
use crate::plugins::kept::placed::seen::led_to;
use crate::plugins::kept::placed::standing::{self, on_this_computer};
use crate::plugins::kept::placed::{
    self, all_of, card, changed, granted, kept, private_of, read, taken_away,
};
use crate::plugins::kept::scripts::places_changed;
use crate::plugins::kept::watches;
use crate::{Answer, Refusal};

/// The person's yes: only to what this sheet showed them.
#[tauri::command(async)]
pub fn plugin_placed_yes(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    approved: tauri::State<'_, Approved>,
    placing: tauri::State<'_, Placing>,
    id: String,
    sheet: String,
    tickets: Vec<String>,
) -> Answer<Vec<PlaceCard>> {
    let (_, asked) = asked_now(&placing, &approved, (&id, &sheet, window.label()))?;
    let chosen = tickets
        .iter()
        .map(|one| asked.offers.get(one).cloned())
        .collect::<Option<Vec<Placed>>>()
        .filter(|all| !all.is_empty())
        .ok_or_else(|| Refusal::of("stopped"))?;
    let private = private_of(&app);
    let told = |why: Refused| {
        Refusal::of(match why {
            Refused::Full => "placesFull",
            Refused::Cancelled => "stopped",
            _ => "unwritable",
        })
    };
    // Removed or changed since it was asked, it would find this waiting for it when it came back.
    let still = || {
        let now = approved.record(&id);
        match now.is_some_and(|one| one.print == asked.print) {
            true => Ok(()),
            false => Err(Refused::Cancelled),
        }
    };
    let ids: Vec<String> = chosen.iter().map(|one| one.id.clone()).collect();
    let chosen = if asked.once {
        // Asked before the lock, which the window's thread takes: the answer may wait for the disk.
        still().and_then(|()| placing.keep_once(&id, &asked, chosen))
    } else {
        given(
            (&private, &|place| {
                let_go(&app, &private, (&id, place), None)
            }),
            &id,
            (chosen, asked.name.as_deref()),
            still,
        )
    }
    .map_err(told)?;
    if !asked.once {
        // What is chosen wins over an old no, also when that no could not be cleared.
        let _ = placed::chosen_here(&private, &id, ids.iter().map(String::as_str));
    }
    // What waited for a folder goes to it now.
    wake(&app, Wake::Look);
    if !asked.once {
        places_changed(&app, &id)?;
    }
    placing.answered(&id, window.label());
    watches::moved(&app, PLACES, Some(&id));
    on_this_computer(|here| {
        chosen
            .iter()
            .map(|one| card(here, one, asked.once))
            .collect()
    })
    .ok_or_else(|| Refusal::of("unwritable"))
}

/// What was said of the passwords of that source goes.
type Forgets<'a> = &'a dyn Fn(&str) -> std::io::Result<()>;

/// Keeps for good the places the person said yes to, while it still stands.
pub(crate) fn given(
    (private, forget): (&Path, Forgets<'_>),
    id: &str,
    (chosen, named): (Vec<Placed>, Option<&str>),
    still: impl FnOnce() -> Result<(), Refused>,
) -> Result<Vec<Placed>, Refused> {
    changed(private, id, |all| {
        still()?;
        let before = all.clone();
        let now = kept(all, chosen, named)?;
        for one in now.iter().filter(|one| !had(&before, one)) {
            // What was said when it was given another time does not come back with it.
            forget(&passed::source_of(&one.id)).map_err(|_| Refused::Failed)?;
        }
        Ok(now)
    })
}

fn had(before: &Places, one: &Placed) -> bool {
    before
        .get(&one.id)
        .is_some_and(|old| old.real == one.real && old.distro == one.distro && old.kind == one.kind)
}

fn pointed(
    (window, app): (&tauri::WebviewWindow, &tauri::AppHandle),
    approved: &Approved,
    (id, place, file): (&str, &str, Option<String>),
) -> Answer<Option<String>> {
    let record = approved.record(id).ok_or_else(|| Refusal::of("stopped"))?;
    let file: Option<Inside> = file
        .map(|one| serde_json::from_value(one.into()))
        .transpose()
        .map_err(|_| Refusal::of("invalid"))?;
    let private = private_of(app);
    let (kept, once) =
        all_of(app, &private, id, window.label()).map_err(|_| Refusal::of("failed"))?;
    let needs = |id| granted(&record, id);
    on_this_computer(|here| led_to(here, &needs, (&kept, &once), place, file.as_ref()))
        .ok_or_else(|| Refusal::of("failed"))
}

/// The whole path of one file of a place, which Tisty's window copies and the plugin is never told.
#[tauri::command(async)]
pub fn plugin_placed_at(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    approved: tauri::State<'_, Approved>,
    id: String,
    place: String,
    file: Option<String>,
) -> Answer<Option<String>> {
    pointed((&window, &app), &approved, (&id, &place, file))
}

/// Shows it in the folder it is in, picked out and never opened. Looked for again, since it may not be there any more.
#[tauri::command(async)]
pub fn plugin_placed_show(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    approved: tauri::State<'_, Approved>,
    id: String,
    place: String,
    file: Option<String>,
) -> Answer<()> {
    let at = pointed((&window, &app), &approved, (&id, &place, file))?;
    let at = at.ok_or_else(|| Refusal::of("gone"))?;
    crate::show(Path::new(&at), &at)
}

/// One place as the person sees it in Settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Seen {
    place: String,
    title: String,
    at: String,
    uses: Vec<PlaceUse>,
    endings: Vec<String>,
    state: PlaceState,
    distro: Option<String>,
}

#[tauri::command(async)]
pub fn plugin_placed(app: tauri::AppHandle, id: String) -> Answer<Vec<Seen>> {
    let private = private_of(&app);
    let all = read(&private, &id).map_err(|_| Refusal::of("unwritable"))?;
    on_this_computer(|here| {
        all.iter()
            .map(|one| Seen {
                place: one.id.clone(),
                title: one.title.clone(),
                at: standing::shown(&one.at),
                uses: one.uses.clone(),
                endings: one.endings.clone(),
                state: here.stands(one).state,
                distro: one.distro.as_ref().map(|distro| distro.name.clone()),
            })
            .collect()
    })
    .ok_or_else(|| Refusal::of("unwritable"))
}

/// Taken back from the next call on, whether the plugin is open or not.
#[tauri::command(async)]
pub fn plugin_placed_forget(app: tauri::AppHandle, id: String, place: String) -> Answer<()> {
    let private = private_of(&app);
    taken_away(&private, &id, &place).map_err(|_| Refusal::of("unwritable"))?;
    wake(&app, Wake::Look);
    watches::moved(&app, PLACES, Some(&id));
    let forget = |place: &str| let_go(&app, &private, (&id, place), None);
    unsaid_and_stopped(forget, &place, || places_changed(&app, &id))
}

// The folder is already taken back: what runs in it stops even when what was said of its passwords cannot be forgotten.
pub(crate) fn unsaid_and_stopped(
    forget: impl FnOnce(&str) -> std::io::Result<()>,
    place: &str,
    stop: impl FnOnce() -> Answer<()>,
) -> Answer<()> {
    let unsaid = forget(&passed::source_of(place)).map_err(|_| Refusal::of("unwritable"));
    let stopped = stop();
    unsaid.and(stopped)
}

/// The page that asked is gone, and with it what was for one time alone.
#[tauri::command]
pub fn plugin_placed_page_gone(
    window: tauri::WebviewWindow,
    placing: tauri::State<'_, Placing>,
    id: String,
) {
    placing.page_closed(&id, window.label());
}

/// A removed plugin takes with it what the person said of the passwords in its places, and then the places.
pub fn forget(private: &Path, id: &str) -> std::io::Result<()> {
    passed::forget(private, id)?;
    placed::forget(private, id)
}

#[cfg(test)]
#[path = "placed_test.rs"]
mod tests;
