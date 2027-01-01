//! What a person is asked before a plugin has a place outside Tisty: what the sheet offers them, and what they look for
//! by hand.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;
use tauri::Manager;
use tauri_plugin_dialog::DialogExt;
use tisty_platform::{Current, FolderNotices};
use tisty_plugin::calls::files::{
    PlaceCard, PlaceKind, PlaceState, PlaceTitle, PlaceUse, PlacesAsk, Suggest,
};
use tisty_plugin::calls::noticed::HEAR;
use tisty_plugin::calls::{Fault, Refused};
use tisty_plugin::placed::{Placed, Places, endings};
use tisty_plugin::record::Installed;
use ulid::Ulid;

use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::placed::asked::{Placing, Sheet, asked_now};
use crate::plugins::kept::placed::led::{Called, Look, tied_to};
use crate::plugins::kept::placed::standing::{self, Here, on_this_computer};
use crate::plugins::kept::placed::{all_of, card, granted, may, private_of};
use crate::wiring::places::Registered;
use crate::{Answer, Refusal, Session, held};

const WSL: &str = "platform.wsl";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Offer {
    ticket: String,
    title: String,
    at: String,
    /// Where it leads, when it is a link.
    leads: Option<String>,
    /// Whether it is there now. One that is not counts once it is.
    there: bool,
    distro: Option<String>,
}

/// A place and where it is: a plugin may have said what it is called, so the person never reads the one without the other.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Named {
    title: String,
    at: String,
}

impl Named {
    fn of(one: &Placed) -> Self {
        Self {
            title: one.title.clone(),
            at: standing::shown(&one.at),
        }
    }
}

/// What the window draws. The plugin is told `had` alone.
#[derive(Debug, Clone, Serialize)]
pub struct Shown {
    sheet: String,
    kind: PlaceKind,
    uses: Vec<PlaceUse>,
    /// Of the files that come from a folder, when it is not of all.
    endings: Vec<String>,
    once: bool,
    again: Option<Named>,
    /// Whether it asks for one place alone, which keeps its name wherever it goes.
    alone: bool,
    offers: Vec<Offer>,
    /// The distributions that are not running, so nobody looked in them.
    stopped: BTreeSet<String>,
    /// Whether the folders above keep their name while it listens to these.
    held: bool,
    /// All it asks for was given before, so there is nothing to ask. Told without a look at anything else: whether
    /// the person is asked must say nothing of what is on their disk.
    whole: bool,
    had: Vec<PlaceCard>,
}

fn offered(one: &Placed) -> (String, Offer) {
    let ticket = Ulid::generate().to_string();
    let plain = |at: &Path| standing::shown(at);
    let leads = (!standing::same(&one.real, &one.at)).then(|| plain(&one.real));
    let offer = Offer {
        ticket: ticket.clone(),
        title: one.title.clone(),
        at: plain(&one.at),
        leads: leads.filter(|real| *real != plain(&one.at)),
        there: one.at.exists(),
        distro: one.distro.as_ref().map(|distro| distro.name.clone()),
    };
    (ticket, offer)
}

/// Whether a mirror of the plugin goes to the place of that name, though this computer may not have it yet.
pub type Mirrored<'a> = &'a dyn Fn(&str) -> bool;

/// What the plugin has already goes back as it is; the rest is for the person to look at.
fn sheet(
    here: &Here<'_>,
    record: &Installed,
    window: &str,
    asked: PlacesAsk,
    (kept, mirrored, called): (&Places, Mirrored<'_>, Called<'_>),
) -> Result<(Sheet, Shown), Refused> {
    let once = asked.once.0.unwrap_or(false);
    let mut uses: Vec<PlaceUse> = Vec::new();
    for one in asked.uses {
        if !uses.contains(&one) {
            uses.push(one);
        }
    }
    if uses.is_empty() {
        return Err(Refused::Invalid);
    }
    may(record, &uses, asked.kind, once)?;
    let said = asked.endings.0.into_iter().flatten().collect::<Vec<_>>();
    let said = said.iter().map(|one| one.as_str());
    // Elsewhere they only filter what the picker shows, which on Linux tells capitals apart.
    let (endings, told) = match brings(asked.kind, &uses) {
        true => {
            let told = endings(said).ok_or(Refused::Invalid)?;
            (told.clone(), told)
        }
        false => {
            let bare = said.map(|one| one.trim_start_matches('.').to_owned());
            (bare.collect(), Vec::new())
        }
    };
    let distros = asked.distros.0.unwrap_or(false);
    if distros {
        granted(record, WSL)?;
    }
    let name = asked.place.0.as_ref().map(|one| one.as_str());
    let again = name.and_then(|name| kept.get(name)).cloned();
    if let Some(name) = name {
        let kind = match &again {
            Some(one) => one.kind,
            // For once it would go with the page, and a mirror takes folders alone.
            None if !once && mirrored(name) => PlaceKind::Folder,
            None => return Err(Refused::Missing),
        };
        if kind != asked.kind || asked.suggest.0.is_some() {
            return Err(Refused::Invalid);
        }
    }
    let look = Look {
        here,
        called,
        kind: asked.kind,
        uses: &uses,
        endings: &told,
    };
    let suggested: Vec<Suggest> = asked.suggest.0.into_iter().flatten().collect();
    let names: BTreeSet<&str> = suggested.iter().map(|one| one.place.as_str()).collect();
    if names.len() < suggested.len() {
        return Err(Refused::Invalid);
    }
    let enough = |old: &Placed| {
        old.kind == asked.kind
            && uses.iter().all(|one| old.uses.contains(one))
            && (!brings(asked.kind, &uses) || old.brings(&told))
    };
    let given = |one: &Suggest| {
        kept.get(one.place.as_str())
            .filter(|old| {
                enough(old)
                    && old
                        .suggested
                        .as_ref()
                        .is_none_or(|told| told.at == one.at.as_str())
            })
            .filter(|old| still_there(here, old))
    };
    let all: Option<Vec<&Placed>> = match &again {
        Some(old) => {
            (enough(old) && here.stands(old).state == PlaceState::Ready).then(|| vec![old])
        }
        None if suggested.is_empty() || distros => None,
        None => suggested.iter().map(given).collect(),
    };
    let whole = all.is_some();
    let mut had: Vec<PlaceCard> = all
        .iter()
        .flatten()
        .map(|one| card(here, one, once))
        .collect();
    let (mut found, mut stopped) = (Vec::new(), BTreeSet::new());
    let within: Vec<Option<&Registered>> = match distros {
        true => std::iter::once(None)
            .chain(
                here.distros()
                    .iter()
                    .filter(|(_, runs)| *runs)
                    .map(|(one, _)| Some(one)),
            )
            .collect(),
        false => vec![None],
    };
    if distros {
        stopped.extend(
            here.distros()
                .iter()
                .filter(|(_, runs)| !runs)
                .map(|(one, _)| one.name.clone()),
        );
    }
    for one in suggested.iter().filter(|_| !whole) {
        for inside in &within {
            let title = one.title.0.as_ref().map(PlaceTitle::as_str);
            let suggesting = (one.place.as_str(), one.at.as_str(), title);
            for new in look.suggested(suggesting, *inside, &mut stopped) {
                match kept.get(&new.id) {
                    Some(old) if gives(here, old, &new) => had.push(card(here, old, once)),
                    _ => found.push(new),
                }
            }
        }
    }
    // The one it asks about, when it is only to do more there.
    if let Some(old) = again.as_ref().filter(|_| !whole)
        && here.stands(old).state == PlaceState::Ready
    {
        found.push(Placed {
            uses: uses.clone(),
            endings: told.clone(),
            ..old.clone()
        });
    }
    let ticket = Ulid::generate().to_string();
    let (mut offers, mut shown) = (BTreeMap::new(), Vec::new());
    for one in found {
        let (key, offer) = offered(&one);
        shown.push(offer);
        offers.insert(key, one);
    }
    let heard = !once && asked.kind == PlaceKind::Folder && uses.contains(&PlaceUse::Read);
    let held = heard && Current::HOLDS_THOSE_ABOVE && granted(record, HEAR).is_ok();
    let shown = Shown {
        sheet: ticket.clone(),
        kind: asked.kind,
        uses: uses.clone(),
        endings: told,
        once,
        again: again.as_ref().map(Named::of),
        alone: name.is_some(),
        offers: shown,
        stopped,
        held,
        whole,
        had,
    };
    let sheet = Sheet {
        ticket,
        print: record.print.clone(),
        window: window.to_owned(),
        kind: asked.kind,
        uses,
        once,
        endings,
        name: name.map(str::to_owned),
        offers,
    };
    Ok((sheet, shown))
}

/// Whether what was given before is all that is asked now, in the same folder.
fn gives(here: &Here<'_>, old: &Placed, new: &Placed) -> bool {
    // One the person looked for by hand under that name stands for the suggestion.
    let same = old.real == new.real && old.distro == new.distro;
    (same || old.suggested.is_none())
        && old.kind == new.kind
        && new.uses.iter().all(|one| old.uses.contains(one))
        && (!brings(new.kind, &new.uses) || old.brings(&new.endings))
        && still_there(here, old)
}

/// Whether it is a folder that files come from, the only place where their endings count.
fn brings(kind: PlaceKind, uses: &[PlaceUse]) -> bool {
    kind == PlaceKind::Folder && uses.contains(&PlaceUse::In)
}

/// Whether it is the one the person said yes to, though it may not be reached now.
fn still_there(here: &Here<'_>, old: &Placed) -> bool {
    let state = here.stands(old).state;
    !matches!(state, PlaceState::Moved | PlaceState::Unset)
}

/// The names in the person's language.
fn called(app: &tauri::AppHandle) -> Called<'static> {
    let session = app.state::<Mutex<Session>>();
    let lang = crate::native::lang(held(&session).locale.as_deref());
    let said = |key| tisty_core::i18n::t(lang, key);
    (said("core.homeFolder"), said("core.wholeDrive"))
}

/// What places.ask looks up before the person is shown anything. The window asks them, and says what they chose.
pub fn ask(
    app: &tauri::AppHandle,
    window: &str,
    record: &Installed,
    asked: PlacesAsk,
    mirrored: Mirrored<'_>,
) -> Result<Shown, Fault> {
    let (kept, for_once) = all_of(app, &private_of(app), &record.id, window)?;
    let called = called(app);
    let once = asked.once.0.unwrap_or(false);
    let before = if once { &for_once } else { &kept };
    let (sheet, shown) =
        on_this_computer(|here| sheet(here, record, window, asked, (before, mirrored, called)))
            .ok_or(Refused::Failed)??;
    app.state::<Placing>().ask(&record.id, sheet);
    Ok(shown)
}

/// The system's own picker. What the person chooses there joins what the sheet offers, and is given nothing yet.
#[tauri::command(async)]
pub fn plugin_placed_pick(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    approved: tauri::State<'_, Approved>,
    placing: tauri::State<'_, Placing>,
    id: String,
    sheet: String,
) -> Answer<Vec<Offer>> {
    let (_, asked) = asked_now(&placing, &approved, (&id, &sheet, window.label()))?;
    let dialog = window.dialog().file().set_parent(&window);
    let chosen = match asked.kind {
        PlaceKind::Folder => dialog.blocking_pick_folder().map(|one| vec![one]),
        PlaceKind::Files => {
            let endings: Vec<&str> = asked.endings.iter().map(String::as_str).collect();
            let dialog = match endings.is_empty() {
                true => dialog,
                false => dialog.add_filter(endings.join(", "), &endings),
            };
            match asked.name.is_some() {
                true => dialog.blocking_pick_file().map(|one| vec![one]),
                false => dialog.blocking_pick_files(),
            }
        }
    };
    let chosen: Vec<PathBuf> = chosen
        .into_iter()
        .flatten()
        .filter_map(|one| one.into_path().ok())
        .collect();
    if chosen.is_empty() {
        return Ok(Vec::new());
    }
    let called = called(&app);
    let found = on_this_computer(|here| picked(here, &asked, chosen, called))
        .flatten()
        .ok_or_else(|| Refusal::of("placeShut"))?;
    let (offers, joining): (Vec<Offer>, Vec<_>) = found
        .into_iter()
        .map(|one| {
            let (ticket, offer) = offered(&one);
            (offer, (ticket, one))
        })
        .unzip();
    placing.offer((&id, window.label()), &sheet, joining)?;
    Ok(offers)
}

fn picked(
    here: &Here<'_>,
    sheet: &Sheet,
    chosen: Vec<PathBuf>,
    called: Called<'_>,
) -> Option<Vec<Placed>> {
    let endings = match brings(sheet.kind, &sheet.uses) {
        true => sheet.endings.as_slice(),
        false => &[],
    };
    let look = Look {
        here,
        called,
        kind: sheet.kind,
        uses: &sheet.uses,
        endings,
    };
    chosen
        .into_iter()
        .map(|at| {
            let made = || Ulid::generate().to_string().to_lowercase();
            let id = sheet.name.clone().unwrap_or_else(made);
            let inside = match here.into(&at) {
                Ok(None) => return look.placed(id, at, &here.home),
                Ok(Some((one, true))) => one,
                _ => return None,
            };
            let home = here.home_in(inside).unwrap_or_else(|| here.home.clone());
            Some(Placed {
                distro: Some(tied_to(inside)),
                ..look.placed(id, at, &home)?
            })
        })
        .collect()
}

#[cfg(test)]
#[path = "placed_testing.rs"]
pub(crate) mod testing;
#[cfg(test)]
#[path = "placed_test.rs"]
mod tests;
